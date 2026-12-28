use serde::{Deserialize, Serialize};

/// Money is counted in whole hundredths so sums stay exact.
pub type Cents = i64;

/// Largest single amount. Keeps sums far from overflow and exact when shown by JavaScript.
const MAX_AMOUNT: Cents = 100_000_000_000_000;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub date: String,
    /// Negative when money was taken out.
    pub amount: Cents,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Goal {
    pub id: u32,
    pub name: String,
    pub price: Cents,
    pub bought: bool,
    pub entries: Vec<Entry>,
}

impl Goal {
    pub fn saved(&self) -> Cents {
        self.entries.iter().map(|e| e.amount).sum()
    }

    pub fn to_go(&self) -> Cents {
        (self.price - self.saved()).max(0)
    }

    pub fn record(&mut self, date: String, amount: Cents) -> Result<(), String> {
        if self.saved() + amount < 0 {
            return Err("That is more than you have saved for this goal.".into());
        }
        self.entries.push(Entry { date, amount });
        Ok(())
    }

    pub fn remove_entry(&mut self, index: usize) -> Result<(), String> {
        let entry = self
            .entries
            .get(index)
            .ok_or("That entry is already gone.")?;
        if self.saved() - entry.amount < 0 {
            return Err("You took out money that this entry added. Remove that one first.".into());
        }
        self.entries.remove(index);
        Ok(())
    }
}

pub fn next_id(goals: &[Goal]) -> u32 {
    goals.iter().map(|g| g.id).max().unwrap_or(0) + 1
}

/// Reads a plain decimal such as "1200" or "12.5". `None` unless it is above zero.
pub fn parse_amount(text: &str) -> Option<Cents> {
    let (whole, fraction) = text.trim().split_once('.').unwrap_or((text.trim(), ""));
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if !digits(whole) || !digits(fraction) || fraction.len() > 2 {
        return None;
    }
    let amount: Cents = format!("{whole}{fraction:0<2}").parse().ok()?;
    (1..=MAX_AMOUNT).contains(&amount).then_some(amount)
}

/// Reads saved data or a backup file, refusing anything the app could not have written.
pub fn parse_goals(text: &str) -> Result<Vec<Goal>, String> {
    let goals: Vec<Goal> =
        serde_json::from_str(text).map_err(|_| "This file is not a savings goals backup.")?;
    let mut ids = std::collections::HashSet::new();
    let valid = goals.iter().all(|g| {
        ids.insert(g.id)
            && g.id < u32::MAX
            && !g.name.trim().is_empty()
            && (1..=MAX_AMOUNT).contains(&g.price)
            && g.entries
                .iter()
                .all(|e| (-MAX_AMOUNT..=MAX_AMOUNT).contains(&e.amount))
            && g.saved() >= 0
    });
    if valid {
        Ok(goals)
    } else {
        Err("This backup has goals that do not add up.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn goal(amounts: &[Cents]) -> Goal {
        let entries = amounts.iter().map(|&amount| Entry {
            date: "2026-12-29".into(),
            amount,
        });
        Goal {
            id: 1,
            name: "Bike".into(),
            price: 1000,
            bought: false,
            entries: entries.collect(),
        }
    }

    #[test]
    fn amounts() {
        for (text, cents) in [
            ("1200", 120000),
            ("12.5", 1250),
            ("0.29", 29),
            (".5", 50),
            ("7.", 700),
        ] {
            assert_eq!(parse_amount(text), Some(cents), "{text}");
        }
        for text in [
            "",
            ".",
            "0",
            "-5",
            "+5",
            "1e5",
            "1.234",
            "1,5",
            "abc",
            "99999999999999999999",
        ] {
            assert_eq!(parse_amount(text), None, "{text}");
        }
    }

    #[test]
    fn savings_never_go_below_zero() {
        let mut g = goal(&[500]);
        assert!(g.record(String::new(), -501).is_err());
        assert!(g.record(String::new(), -400).is_ok());
        assert!(g.remove_entry(0).is_err());
        assert!(g.remove_entry(9).is_err());
        assert!(g.remove_entry(1).is_ok());
        assert_eq!((g.saved(), g.to_go()), (500, 500));
        assert_eq!(goal(&[1500]).to_go(), 0);
    }

    #[test]
    fn backups() {
        let goals = vec![goal(&[500, -100])];
        assert_eq!(
            parse_goals(&serde_json::to_string(&goals).unwrap()),
            Ok(goals)
        );
        assert!(parse_goals("nope").is_err());
        let refused =
            |goals: Vec<Goal>| parse_goals(&serde_json::to_string(&goals).unwrap()).is_err();
        assert!(refused(vec![goal(&[-1])]));
        assert!(refused(vec![goal(&[]), goal(&[])]));
        assert!(refused(vec![Goal {
            price: 0,
            ..goal(&[])
        }]));
    }
}
