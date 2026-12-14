// One cache per Pages preview and revision. Leave other same-origin apps alone.
const prefix = "gridvail:" + self.registration.scope;
const cacheName = prefix + "e97f2898c97fec82";
const assets = ["./", "./index.html", "./display.css", "./gate.svg", "./unscii-8.ttf", "./app.js",
  "./wrist.js", "./draw.js", "./dungeon.js", "./dungeon_bg.wasm"]
  .map(path => new URL(path, self.registration.scope).href);

self.addEventListener("install", event => {
  event.waitUntil(caches.open(cacheName).then(cache => cache.addAll(assets)));
});
self.addEventListener("activate", event => {
  event.waitUntil(caches.keys().then(names => Promise.all(names
    .filter(name => name.startsWith(prefix) && name !== cacheName)
    .map(name => caches.delete(name)))));
});
self.addEventListener("fetch", event => {
  const { request } = event;
  if (request.method !== "GET" || !assets.includes(request.url)) return;
  event.respondWith(caches.open(cacheName).then(cache => cache.match(request))
    .catch(() => null).then(response => response || fetch(request)));
});
