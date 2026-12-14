// One cache per Pages preview and revision. Leave other same-origin apps alone.
const prefix = "gridvail:" + self.registration.scope;
const options = new URL(self.location.href).searchParams;
const fast = !options.has("webgl");
const cacheName = prefix + "6746841a63b9b47c" + (fast ? "-fast" : "");
const assets = ["./full/gridvail.js","./full/gridvail_bg.wasm","./full/snippets/pav_ecs_game_bevy_port-ddecd9e91a342c15/web/display.mjs","./full/snippets/pav_ecs_game_bevy_port-ddecd9e91a342c15/web/options.mjs", "./scene.html", "./", "./index.html", "./display.css", "./gate.svg", "./unscii-8.ttf", "./app.js",
  "./wrist.js", "./animated.js", "./draw.js", "./dungeon.js", "./dungeon_bg.wasm"]
  .filter(path => !fast || (!path.startsWith("./full/") && path !== "./scene.html"))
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
  if (request.mode === "navigate" &&
      (url.pathname.endsWith("/scene.html") || url.pathname === new URL(self.registration.scope).pathname)) {
    url.search = "";
  }
  if (request.method !== "GET" || !assets.includes(url.href)) return;
  event.respondWith(caches.open(cacheName).then(cache => cache.match(url.href))
    .catch(() => null).then(response => response || fetch(request)));
});
