mod goals;

use goals::{Cents, Goal, next_id, parse_amount, parse_goals};
use leptos::{ev, html, prelude::*, task::spawn_local};
use wasm_bindgen::prelude::*;

const STORAGE_KEY: &str = "savings-goals";

// Defined in web/glue.js.
#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name = formatMoney)]
    fn format_money(cents: f64) -> String;
    #[wasm_bindgen(js_name = formatDate)]
    fn format_date(iso: &str) -> String;
    fn today() -> String;
    #[wasm_bindgen(js_name = saveFile)]
    fn save_file(name: &str, text: &str);
    #[wasm_bindgen(js_name = pickedText, catch)]
    async fn picked_text(input: &web_sys::HtmlInputElement) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(js_name = keepOffline)]
    fn keep_offline();
    #[wasm_bindgen(js_name = bootDone)]
    fn boot_done();
}

const AMOUNT_HELP: &str =
    "Type an amount above zero, with no dots or commas between thousands. For example 1200.";

fn money(cents: Cents) -> String {
    format_money(cents as f64)
}

fn storage() -> Option<web_sys::Storage> {
    window().local_storage().ok().flatten()
}

#[derive(Clone, Copy)]
struct Store {
    goals: RwSignal<Vec<Goal>>,
    /// Saved data that could not be read. Kept untouched until a backup replaces it.
    broken: RwSignal<Option<String>>,
    error: RwSignal<Option<String>>,
}

impl Store {
    fn load() -> Self {
        let text = storage().and_then(|s| s.get_item(STORAGE_KEY).ok().flatten());
        let (goals, broken) = match text {
            None => (vec![], None),
            Some(text) => match parse_goals(&text) {
                Ok(goals) => (goals, None),
                Err(_) => (vec![], Some(text)),
            },
        };
        Self {
            goals: RwSignal::new(goals),
            broken: RwSignal::new(broken),
            error: RwSignal::new(None),
        }
    }

    /// Applies an edit only once it is safely stored. Returns whether it was.
    fn change(self, edit: impl FnOnce(&mut Vec<Goal>) -> Result<(), String>) -> bool {
        let mut goals = self.goals.get_untracked();
        let result = edit(&mut goals).and_then(|()| {
            let text = serde_json::to_string(&goals).map_err(|e| e.to_string())?;
            storage()
                .and_then(|s| s.set_item(STORAGE_KEY, &text).ok())
                .ok_or("Your phone refused to save this. Free up some space and try again.".into())
        });
        let saved = result.is_ok();
        self.error.set(result.err());
        if saved {
            self.goals.set(goals);
        }
        saved
    }

    fn change_goal(self, id: u32, edit: impl FnOnce(&mut Goal) -> Result<(), String>) -> bool {
        self.change(|goals| {
            edit(
                goals
                    .iter_mut()
                    .find(|g| g.id == id)
                    .ok_or("That goal is already gone.")?,
            )
        })
    }
}

fn main() {
    if !cfg!(debug_assertions) {
        keep_offline();
    }
    leptos::mount::mount_to_body(App);
    boot_done();
}

/// Moves keyboard and VoiceOver users to the top of a page that just appeared.
fn focus_heading() {
    request_animation_frame(|| {
        let heading = document().query_selector("main h1").ok().flatten();
        if let Some(heading) = heading.and_then(|h| h.dyn_into::<web_sys::HtmlElement>().ok()) {
            let _ = heading.focus();
        }
    });
}

fn goal_in_url() -> Option<u32> {
    window()
        .location()
        .hash()
        .ok()?
        .strip_prefix('#')?
        .parse()
        .ok()
}

fn go_to_list() {
    let _ = window().location().set_hash("");
}

#[component]
fn App() -> impl IntoView {
    let store = Store::load();
    provide_context(store);
    let selected = RwSignal::new(goal_in_url());
    window_event_listener(ev::hashchange, move |_| {
        store.error.set(None);
        selected.set(goal_in_url());
        window().scroll_to_with_x_and_y(0.0, 0.0);
        focus_heading();
    });
    let open_goal = Memo::new(move |_| {
        selected
            .get()
            .filter(|id| store.goals.with(|goals| goals.iter().any(|g| g.id == *id)))
    });

    view! {
        <main>
            <p class="error" role="alert">{move || store.error.get()}</p>
            {move || match (store.broken.get(), open_goal.get()) {
                (Some(text), _) => view! { <Broken text /> }.into_any(),
                (None, Some(id)) => view! { <GoalPage id /> }.into_any(),
                (None, None) => view! { <GoalList /> }.into_any(),
            }}
        </main>
    }
}

#[component]
fn Broken(text: String) -> impl IntoView {
    view! {
        <h1 tabindex="-1">"Your goals could not be read"</h1>
        <p>"The saved data on this phone is damaged. Nothing has been deleted. Keep a copy of it, then restore your last backup."</p>
        <div class="actions">
            <button type="button" on:click=move |_| save_file("savings-goals-damaged.json", &text)>
                "Keep a copy"
            </button>
            <RestoreButton />
        </div>
    }
}

#[component]
fn GoalList() -> impl IntoView {
    let store = expect_context::<Store>();
    let form = NodeRef::<html::Details>::new();
    let tags = move |bought: bool| {
        store.goals.with(|goals| {
            goals
                .iter()
                .filter(|g| g.bought == bought)
                .cloned()
                .map(tag_link)
                .collect_view()
        })
    };
    let empty = Memo::new(move |_| store.goals.with(Vec::is_empty));
    let any_bought = Memo::new(move |_| store.goals.with(|goals| goals.iter().any(|g| g.bought)));
    let add = move |name, price| {
        let added = store.change(|goals| {
            goals.push(Goal {
                id: next_id(goals),
                name,
                price,
                ..Default::default()
            });
            Ok(())
        });
        if let (true, Some(form)) = (added, form.get_untracked()) {
            form.set_open(false);
        }
        added
    };

    view! {
        <h1 tabindex="-1">"Savings goals"</h1>
        <Show when=move || empty.get()>
            <p>"What do you want to buy? Write it on a tag, then add money whenever you put some aside."</p>
        </Show>
        <div class="tags">{move || tags(false)}</div>
        <details class="blank" node_ref=form open=move || empty.get()>
            <summary>"Add a goal"</summary>
            <GoalForm submit="Add this goal" on_submit=add />
        </details>
        <Show when=move || any_bought.get()>
            <h2>"Bought"</h2>
            <div class="tags">{move || tags(true)}</div>
        </Show>
        <section class="backup">
            <h2>"Backup"</h2>
            <p>"Your goals are stored only on this phone. Save a backup file now and then, in case the app is removed."</p>
            <div class="actions">
                <Show when=move || !empty.get()>
                    <button
                        type="button"
                        on:click=move |_| {
                            if let Ok(text) = store.goals.with(serde_json::to_string) {
                                save_file(&format!("savings-goals-{}.json", today()), &text);
                            }
                        }
                    >
                        "Save backup"
                    </button>
                </Show>
                <RestoreButton />
            </div>
        </section>
    }
}

fn tag_link(goal: Goal) -> impl IntoView {
    view! {
        <a class="tag" href=format!("#{}", goal.id)>
            <h2>{goal.name.clone()}</h2>
            {amounts(&goal)}
        </a>
    }
}

fn amounts(goal: &Goal) -> impl IntoView + use<> {
    let saved = goal.saved();
    let status = match goal.to_go() {
        _ if goal.bought => "Bought".to_string(),
        0 => "You can buy it".to_string(),
        to_go => format!("{} to go", money(to_go)),
    };
    view! {
        <p class="saved"><strong>{money(saved)}</strong>" of "{money(goal.price)}</p>
        <progress
            aria-label="Saved so far"
            max=goal.price.to_string()
            value=saved.min(goal.price).to_string()
        ></progress>
        <p class="status">{status}</p>
    }
}

#[component]
fn GoalForm(
    #[prop(optional)] name: String,
    #[prop(optional)] price: Cents,
    submit: &'static str,
    on_submit: impl Fn(String, Cents) -> bool + 'static,
) -> impl IntoView {
    let store = expect_context::<Store>();
    let plain = if price == 0 {
        String::new()
    } else {
        (price as f64 / 100.0).to_string()
    };
    let name = RwSignal::new(name);
    let price = RwSignal::new(plain);
    let is_new = price.with_untracked(String::is_empty);
    let send = move |event: ev::SubmitEvent| {
        event.prevent_default();
        let typed = name.get_untracked().trim().to_string();
        match parse_amount(&price.get_untracked()) {
            _ if typed.is_empty() => store.error.set(Some("Give the goal a name.".into())),
            None => store.error.set(Some(AMOUNT_HELP.into())),
            Some(cents) => {
                if on_submit(typed, cents) && is_new {
                    name.set(String::new());
                    price.set(String::new());
                }
            }
        }
    };

    view! {
        <form on:submit=send>
            <label>
                "What is it?"
                <input type="text" maxlength="60" autocomplete="off" required bind:value=name />
            </label>
            <label>
                "Price"
                <input
                    type="number" inputmode="decimal" min="0.01" step="0.01" required
                    bind:value=price
                />
            </label>
            <button class="primary">
                {submit}
                {move || parse_amount(&price.get()).map(|cents| format!(" for {}", money(cents)))}
            </button>
        </form>
    }
}

#[component]
fn GoalPage(id: u32) -> impl IntoView {
    let store = expect_context::<Store>();
    let goal = Memo::new(move |_| {
        store
            .goals
            .with(|goals| goals.iter().find(|g| g.id == id).cloned())
            .unwrap_or_default()
    });
    let edit_form = NodeRef::<html::Details>::new();
    let history_heading = NodeRef::<html::H2>::new();
    let amount = RwSignal::new(String::new());
    let record = move |sign: Cents| match parse_amount(&amount.get_untracked()) {
        None => store.error.set(Some(AMOUNT_HELP.into())),
        Some(cents) => {
            if store.change_goal(id, |g| g.record(today(), sign * cents)) {
                amount.set(String::new());
            }
        }
    };
    let typed = move || parse_amount(&amount.get()).map(|cents| format!(" {}", money(cents)));
    let edit = move |name, price| {
        let saved = store.change_goal(id, |g| {
            g.name = name;
            g.price = price;
            Ok(())
        });
        if let (true, Some(form)) = (saved, edit_form.get_untracked()) {
            form.set_open(false);
        }
        saved
    };
    let delete = move |_| {
        let question = format!(
            "Delete {} and its history?",
            goal.with_untracked(|g| g.name.clone())
        );
        if window().confirm_with_message(&question).unwrap_or(false)
            && store.change(|goals| {
                goals.retain(|g| g.id != id);
                Ok(())
            })
        {
            go_to_list();
        }
    };
    let history = move || {
        let entries = goal.with(|g| g.entries.clone());
        let rows = entries.into_iter().enumerate().rev().map(|(index, entry)| {
            let sign = if entry.amount < 0 { "\u{2212}" } else { "+" };
            let amount = format!("{sign}{}", money(entry.amount.abs()));
            let date = format_date(&entry.date);
            let label = format!("Remove {amount} from {date}");
            let question = format!("{label}?");
            let remove = move |_| {
                if window().confirm_with_message(&question).unwrap_or(false)
                    && store.change_goal(id, |g| g.remove_entry(index))
                    && let Some(heading) = history_heading.get_untracked()
                {
                    let _ = heading.focus();
                }
            };
            view! {
                <li>
                    <span>{date}</span>
                    <strong>{amount}</strong>
                    <button type="button" aria-label=label on:click=remove>"Remove"</button>
                </li>
            }
        });
        rows.collect_view()
    };
    let bought = Memo::new(move |_| goal.with(|g| g.bought));
    let reached = Memo::new(move |_| goal.with(|g| g.to_go() == 0));
    let has_history = Memo::new(move |_| goal.with(|g| !g.entries.is_empty()));

    view! {
        <nav><a href="#">"All goals"</a></nav>
        <div class="tag">
            <h1 tabindex="-1">{move || goal.with(|g| g.name.clone())}</h1>
            {move || goal.with(amounts)}
        </div>
        <Show when=move || reached.get() || bought.get()>
            <button
                type="button"
                class="wide"
                on:click=move |_| {
                    store.change_goal(id, |g| {
                        g.bought = !g.bought;
                        Ok(())
                    });
                }
            >
                {move || if bought.get() { "Not bought yet" } else { "I bought it" }}
            </button>
        </Show>
        <Show when=move || !bought.get()>
            <form on:submit=move |event| {
                event.prevent_default();
                record(1);
            }>
                <label>
                    "Amount"
                    <input
                        type="number" inputmode="decimal" min="0.01" step="0.01" required
                        bind:value=amount
                    />
                </label>
                <div class="actions">
                    <button class="primary">"Add"{typed}</button>
                    <button type="button" on:click=move |_| record(-1)>"Take out"{typed}</button>
                </div>
            </form>
        </Show>
        <section>
            <h2 tabindex="-1" node_ref=history_heading>"History"</h2>
            <Show when=move || has_history.get() fallback=|| view! { <p>"Nothing saved yet."</p> }>
                <ul>{history}</ul>
            </Show>
        </section>
        <details node_ref=edit_form>
            <summary>"Change name or price"</summary>
            <GoalForm
                name=goal.with_untracked(|g| g.name.clone())
                price=goal.with_untracked(|g| g.price)
                submit="Save"
                on_submit=edit
            />
        </details>
        <button type="button" class="danger" on:click=delete>"Delete this goal"</button>
    }
}

#[component]
fn RestoreButton() -> impl IntoView {
    let store = expect_context::<Store>();
    let restore = move |event: ev::Event| {
        let input = event_target::<web_sys::HtmlInputElement>(&event);
        spawn_local(async move {
            let Some(text) = picked_text(&input)
                .await
                .ok()
                .and_then(|text| text.as_string())
            else {
                return store
                    .error
                    .set(Some("That file could not be opened.".into()));
            };
            let restored = match parse_goals(&text) {
                Ok(goals) => goals,
                Err(error) => return store.error.set(Some(error)),
            };
            let question = "Replace every goal on this phone with the ones in this backup?";
            if store.goals.with_untracked(Vec::is_empty)
                || window().confirm_with_message(question).unwrap_or(false)
            {
                let saved = store.change(|goals| {
                    *goals = restored;
                    Ok(())
                });
                if saved {
                    store.broken.set(None);
                    focus_heading();
                }
            }
        });
    };
    view! {
        <label class="button">
            "Restore backup"
            <input type="file" accept=".json,application/json" on:change=restore />
        </label>
    }
}
