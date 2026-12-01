// Service worker: makes the game work offline.
//
// - Navigations (index.html): network first, so deploys arrive; cached copy offline.
// - Everything else (trunk's content-hashed .wasm/.js/.css, icons): cache first.
// - The app shell and the assets index.html references are cached at install,
//   so the very first visit is enough to play offline afterwards.
// - When a fresh index.html arrives, assets it no longer references are pruned.
// Bump CACHE_VERSION only if this file's caching scheme changes.

const CACHE_VERSION = "v1";
const CACHE = `sudoku-${CACHE_VERSION}`;
const SHELL = ["./", "manifest.webmanifest", "icons/icon-180.png", "icons/icon-192.png", "icons/icon-512.png"];

const scopeUrl = new URL(self.registration.scope);

/** Same-origin asset URLs referenced by an HTML page. */
function assetsOf(html) {
  const urls = new Set();
  for (const match of html.matchAll(/(?:href|src)="([^"]+)"/g)) {
    const url = new URL(match[1], scopeUrl);
    if (url.origin === scopeUrl.origin && url.pathname.startsWith(scopeUrl.pathname)) {
      urls.add(url.href);
    }
  }
  return urls;
}

/** Stores a fresh index.html, caches its assets and drops ones it no longer uses. */
async function refreshShell(response) {
  const cache = await caches.open(CACHE);
  const html = await response.clone().text();
  await cache.put(scopeUrl.href, response);
  const keep = assetsOf(html);
  for (const path of SHELL) keep.add(new URL(path, scopeUrl).href);
  await Promise.all(
    [...keep].map(async (url) => {
      if (!(await cache.match(url))) {
        try {
          await cache.add(url);
        } catch {
          // Offline or missing: it will be fetched on first use.
        }
      }
    }),
  );
  for (const request of await cache.keys()) {
    if (!keep.has(request.url)) await cache.delete(request);
  }
}

self.addEventListener("install", (event) => {
  event.waitUntil(
    (async () => {
      const response = await fetch(scopeUrl.href, { cache: "no-cache" });
      if (response.ok) await refreshShell(response);
      await self.skipWaiting();
    })(),
  );
});

self.addEventListener("activate", (event) => {
  event.waitUntil(
    (async () => {
      const names = await caches.keys();
      await Promise.all(names.filter((n) => n.startsWith("sudoku-") && n !== CACHE).map((n) => caches.delete(n)));
      await self.clients.claim();
    })(),
  );
});

self.addEventListener("fetch", (event) => {
  const { request } = event;
  if (request.method !== "GET" || new URL(request.url).origin !== scopeUrl.origin) return;

  if (request.mode === "navigate") {
    event.respondWith(
      (async () => {
        try {
          // A navigate-mode Request cannot be re-fetched with a RequestInit
          // (that throws and would always fall back to the stale cache), so
          // fetch by URL; "no-cache" revalidates past the HTTP cache.
          const response = await fetch(request.url, { cache: "no-cache" });
          if (response.ok) event.waitUntil(refreshShell(response.clone()));
          return response;
        } catch {
          return (await caches.match(scopeUrl.href)) ?? Response.error();
        }
      })(),
    );
    return;
  }

  event.respondWith(
    (async () => {
      const cached = await caches.match(request);
      if (cached) return cached;
      const response = await fetch(request);
      if (response.ok) {
        const cache = await caches.open(CACHE);
        await cache.put(request, response.clone());
      }
      return response;
    })(),
  );
});
