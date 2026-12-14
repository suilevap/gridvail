// One cache per Pages preview and revision. Leave other same-origin apps alone.
const prefix = "gridvail:" + self.registration.scope;
const basic = new URL(self.location.href).searchParams.has("basic");
const cacheName = prefix + "2239f072a4a67fd4" + (basic ? "-basic" : "");
const assets = ["./full/gridvail.js","./full/gridvail_bg.wasm","./full/snippets/pav_ecs_game_bevy_port-ddecd9e91a342c15/web/display.mjs","./full/snippets/pav_ecs_game_bevy_port-ddecd9e91a342c15/web/options.mjs", "./scene.html", "./", "./index.html", "./display.css", "./gate.svg", "./unscii-8.ttf", "./app.js",
  "./wrist.js", "./draw.js", "./dungeon.js", "./dungeon_bg.wasm"]
  .filter(path => !basic || !path.startsWith("./full/"))
  .map(path => new URL(path, self.registration.scope).href);

self.addEventListener("install", event => {
  const requests = assets.map(url => new Request(url, {cache: "no-cache"}));
  event.waitUntil(caches.open(cacheName).then(cache => cache.addAll(requests)));
});
self.addEventListener("activate", event => {
  event.waitUntil(caches.keys().then(names => Promise.all(names
    .filter(name => name.startsWith(prefix) && name !== cacheName)
    .map(name => caches.delete(name)))));
});
self.addEventListener("fetch", event => {
  const { request } = event;
  const url = new URL(request.url);
  // Map selection is read by the game from location.search. Every map
  // uses the same scene document, even when playing offline.
  if (url.pathname.endsWith("/scene.html")) url.search = "";
  if (request.method !== "GET" || !assets.includes(url.href)) return;
  event.respondWith(caches.open(cacheName).then(cache => cache.match(url.href))
    .catch(() => null).then(response => response || fetch(request)));
});
