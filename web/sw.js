const CACHE = "savings-goals";

// Stores the page with every file it names, so a cached page never lacks its files.
async function refresh() {
  const page = await fetch("./", { cache: "no-cache" });
  if (!page.ok) throw new Error(`Page answered ${page.status}`);
  const html = await page.clone().text();
  const files = [...html.matchAll(/(?:href|src)="([^"]+)"/g)].map((m) => new URL(m[1], registration.scope).href);
  const cache = await caches.open(CACHE);
  const stored = (await cache.keys()).map((request) => request.url);
  await cache.addAll([...new Set(files)].filter((url) => !stored.includes(url)));
  await cache.put("./", page);
  const wanted = [...files, new URL("./", registration.scope).href];
  await Promise.all(stored.filter((url) => !wanted.includes(url)).map((url) => cache.delete(url)));
}

self.addEventListener("install", (event) => event.waitUntil(refresh().then(() => self.skipWaiting())));
self.addEventListener("activate", (event) => event.waitUntil(self.clients.claim()));

self.addEventListener("fetch", (event) => {
  if (event.request.method !== "GET") return;
  if (event.request.mode === "navigate") {
    event.respondWith(caches.match("./").then((hit) => hit || fetch(event.request)));
    event.waitUntil(refresh().catch(() => {})); // offline: keep what is stored
  } else {
    event.respondWith(caches.match(event.request).then((hit) => hit || fetch(event.request)));
  }
});
