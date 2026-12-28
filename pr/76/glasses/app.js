import {animate} from "./animated.js";
import {draw} from "./draw.js";
import {hasBand, watchWrist} from "./wrist.js";

const $ = id => document.getElementById(id);
const canvas = document.querySelector("canvas");
const storageKey = "gridvail.display:" + location.pathname;
const directions = {
  ArrowUp: [0, -1], ArrowDown: [0, 1], ArrowLeft: [-1, 0], ArrowRight: [1, 0],
};
const names = {
  map1: "Dungeon I", map2: "Dungeon II", map3: "Dungeon III",
  hunter_keys: "Hunter", lightTest: "Lights",
};
const label = map => names[map] || map[0].toUpperCase() + map.slice(1);

let engine, maps, game, frame, screen, stopWrist, speech, scene, nextMap, firstSwipe;
const renderer = new URLSearchParams(location.search).get("renderer");
const swipes = [null, directions.ArrowUp, directions.ArrowRight, directions.ArrowDown,
  directions.ArrowLeft, [0, 0]];
let wide = false, twisted = false, wrist = false, voice = false;
let message = "Swipe to move";
let checkpoint = "map1";
try {
  const saved = JSON.parse(localStorage.getItem(storageKey));
  wide = saved?.wide === true;
  voice = saved?.voice === true;
  if (typeof saved?.map === "string" && saved.map) checkpoint = saved.map;
} catch { /* Storage is optional. */ }

function save() {
  try {
    localStorage.setItem(storageKey, JSON.stringify({wide, voice, map: frame.map}));
  } catch { /* Keep playing with in-memory preferences. */ }
}

function speak(text) {
  if (!voice || !speech || document.hidden) return;
  try {
    const cue = new SpeechSynthesisUtterance(text);
    cue.lang = "en-US";
    cue.onerror = e => {
      if (!["interrupted", "canceled"].includes(e.error)) speech = null;
    };
    speech.cancel();
    speech.speak(cue);
  } catch { speech = null; }
}

function redraw() {
  if (screen === "loading") return;
  const paused = screen !== "play" || document.hidden;
  const host = scene?.gridvail;
  const zoomOut = wide !== twisted;
  if (host) {
    if (host.wide !== zoomOut || host.paused !== paused) {
      host.wide = zoomOut;
      host.paused = paused;
      host.wake?.();
    }
  } else if (game && !paused) draw(canvas, frame, zoomOut);
}

function render() {
  $("play").classList.toggle("intro", !frame.position);
  if (!frame.position) {
    $("event").textContent = renderer === "webgl" ? "Entering…" : "Swipe to start";
    return redraw();
  }
  $("level").textContent = label(frame.map);
  $("health").textContent = `HP ${frame.hp}/${frame.max_hp}`;
  $("health").ariaLabel = frame.hp + " health";
  $("count").textContent = frame.keys;
  $("keys").ariaLabel = frame.keys + " keys";
  $("event").textContent = message;
  $("event").classList.toggle("alarm", inDanger() || frame.defeated);
  redraw();
}

function fail(error) {
  console.error(error);
  stopWrist?.();
  screen = "error";
  $("play").inert = $("panel").hidden = true;
  $("loading").hidden = false;
  $("status").textContent = typeof WebAssembly === "undefined"
    ? "WebAssembly unavailable. Check for a glasses update."
    : "Dungeon unavailable. Check your connection and retry.";
  $("retry").hidden = false;
  $("retry").focus();
}
$("retry").onclick = () => location.reload();

// Only cache the large WebGL build if it was explicitly requested.
function cacheGame(worker) {
  Promise.resolve().then(() => navigator.serviceWorker?.register(worker)).catch(() => {});
}

function setMaps(list) {
  maps = list.sort((a, b) => Number(b.startsWith("map")) - Number(a.startsWith("map")));
}

async function loadEngine() {
  if (engine) return;
  const [gameModule] = await Promise.all([
    import("./dungeon.js").then(async module => { await module.default(); return module; }),
    document.fonts.load("16px Unscii"),
  ]);
  engine = gameModule;
  setMaps(engine.maps());
  cacheGame("./sw.js");
}

async function fallback(map) {
  await loadEngine();
  firstSwipe = null;
  game?.free();
  game = new engine.Dungeon(maps.includes(map) ? map : "map1");
  frame = JSON.parse(game.frame());
  canvas.hidden = false;
  message = "Basic view · Swipe";
  save();
  show("play");
}

function loading() {
  screen = "loading";
  syncWrist();
  $("play").inert = $("panel").hidden = true;
  $("loading").hidden = false;
}

async function start(map, intro = false) {
  scene?.remove();
  scene = null;
  loading();
  if (game || renderer === "basic") return fallback(map).catch(fail);
  const webgl = renderer === "webgl";
  if (!webgl) {
    try {
      await loadEngine();
    } catch (error) { return fail(error); }
    if (!maps.includes(map)) map = "map1";
  }
  canvas.hidden = webgl;
  frame = {map};
  message = "Swipe to move";
  const host = {
    wide, paused: document.hidden, moves: [],
    started(list) {
      if (scene?.gridvail !== host) return;
      if (list) setMaps(list);
      this.paused = document.hidden;
      show("play");
      if (webgl) cacheGame("./sw.js?webgl");
      if (firstSwipe) {
        move(...firstSwipe);
        firstSwipe = null;
      }
    },
    status(result) {
      if (scene?.gridvail !== host) return;
      const before = frame;
      frame = result;
      if (before.position) feedback(before, ...swipes[this.step]);
      else {
        save();
        render();
      }
    },
    failed(error) {
      if (scene?.gridvail !== host) return;
      console.warn("Gridvail scene unavailable, switching to basic view", error);
      scene.remove();
      scene = null;
      if (screen !== "play" && screen !== "loading") resume();
      loading();
      fallback(frame.map).catch(fail);
    },
  };
  if (!webgl) {
    scene = {gridvail: host, remove() {}};
    try {
      scene.remove = animate(canvas, engine.Scene, map, intro && !firstSwipe, host, swipes);
      host.started();
    } catch (error) { host.failed(error); }
    return;
  }
  const view = document.createElement("iframe");
  scene = view;
  view.gridvail = host;
  view.inert = true;
  view.tabIndex = -1;
  view.title = "Gridvail";
  view.onload = () => {
    if (!host.connected) host.failed("Missing game frame");
  };
  view.src = "./scene.html?map=" + encodeURIComponent(map);
  $("board").append(view);
}

function move(dx, dy) {
  const host = scene?.gridvail;
  if (host) {
    // Buffer short bursts during an animation. Opening a menu clears any
    // queued swipes so resuming won't walk into danger.
    if (host.moves.length < 2) {
      host.moves.push(swipes.findIndex(v => v && v[0] === dx && v[1] === dy));
      host.wake();
    }
    return;
  }
  const before = frame;
  try {
    game.step(dx, dy);
    frame = JSON.parse(game.frame());
  } catch (error) {
    fail(error);
    return;
  }
  feedback(before, dx, dy);
}

function inDanger() {
  return frame.danger ?? frame.tiles.some(t => t.strike && !t.x && !t.y);
}

function feedback(before, dx, dy) {
  const danger = inDanger();
  const blocked = (dx || dy) && frame.position.every((v, i) => v === before.position[i]);
  if (frame.map !== before.map) save();
  if (frame.defeated) message = "Defeated · Restarted";
  else if (frame.map !== before.map) message = "Entered " + label(frame.map);
  else if (danger) message = frame.hp < before.hp ? "Hit! Move now" : "Incoming strike!";
  else if (frame.hp < before.hp) message = frame.hp + " health left";
  else if (frame.keys > before.keys) message = "Key collected";
  else if (frame.keys < before.keys) message = "Door opened";
  else if (frame.hit) message = "Enemy hit";
  else if (blocked) message = (frame.locked ?? before.tiles.some(t => t.x === dx && t.y === dy && t.glyph === "+"))
    ? "Key needed" : "Blocked";
  else if (!dx && !dy) message = "Waited a turn";
  else if (frame.alert ?? frame.tiles.some(t => t.glyph === "!")) message = "Enemy alerted";
  else message = "Swipe to move";
  if (message !== "Swipe to move") speak(message);
  if (game && screen === "play" && !matchMedia("(prefers-reduced-motion: reduce)").matches) {
    // A brief movement cue makes a step legible even in a uniform hallway.
    const distance = blocked ? -5 : 12;
    canvas.animate?.([{transform: `translate(${dx * distance}px, ${dy * distance}px)`},
      {transform: "none"}], {duration: 125, easing: "ease-out"});
  }
  render();
}

function syncWrist() {
  stopWrist?.();
  stopWrist = null;
  twisted = false;
  if (!wrist || screen !== "play" || document.hidden) return;
  stopWrist = watchWrist(value => {
    twisted = value;
    redraw();
  }, () => {
    wrist = twisted = false;
    message = "Wrist unavailable";
    render();
  });
}

// Only meaningful destinations use history. Back closes the current panel,
// then the game is once again at the native shell boundary.
function openPanel(name) {
  history.pushState({name}, "");
  show(name);
}
function resume() {
  history.go(screen === "menu" ? -1 : -2);
}

function choice(title, action, pressed) {
  const button = document.createElement("button");
  button.textContent = title;
  if (pressed != null) button.setAttribute("aria-pressed", pressed);
  button.onclick = () => {
    try { action(button); } catch (error) { fail(error); }
  };
  $("choices").append(button);
}

function show(name) {
  const previous = screen;
  screen = name;
  syncWrist();
  $("loading").hidden = true;
  $("play").inert = name !== "play";
  if (scene && name !== "play") {
    scene.gridvail.moves.length = 0;
    redraw();
  }
  $("panel").hidden = name === "play";
  if (name === "play") {
    $("board").focus();
    render();
    return;
  }

  $("choices").replaceChildren();
  $("title").textContent = {menu: "Gridvail", maps: "Choose map", guide: "How to play",
    options: "Glasses"}[name];
  $("hint").textContent = "Swipe to choose · Select to confirm";
  if (name === "menu") {
    choice("Resume", resume);
    choice("Wait one turn", () => { move(0, 0); if (screen !== "error") resume(); });
    choice(wide ? "Zoom in" : "Zoom out", () => { wide = !wide; save(); resume(); });
    choice("Maps", () => openPanel("maps"));
    choice("Glasses", () => openPanel("options"));
    choice("How to play", () => openPanel("guide"));
  } else if (name === "maps") {
    $("hint").textContent = "Select to start fresh · Swipe for more";
    for (const map of maps) choice(label(map), () => { nextMap = map; resume(); }, map === frame.map);
  } else if (name === "guide") {
    for (const line of [
      "Swipe to step or attack. Time waits for you.",
      "You are @. Collect ♀ to unlock +. Find > to change dungeons. Purple ░ is a portal.",
      "The triangle points forward. Swipe forward to lunge, sideways to sweep or back to retreat.",
      "Dodge the red × marks before the next strike.",
    ]) {
      const p = document.createElement("p");
      p.textContent = line;
      $("choices").append(p);
    }
    choice("Resume", resume);
  } else if (name === "options") {
    const state = enabled => enabled ? "On" : "Off";
    choice("Speech · " + state(voice), button => {
      if (!speech && !voice) {
        $("hint").textContent = "Speech unavailable. Alerts appear on screen.";
        return;
      }
      voice = !voice;
      save();
      button.textContent = "Speech · " + state(voice);
      button.setAttribute("aria-pressed", voice);
      if (voice) speak("Spoken alerts on");
      else speech?.cancel();
    }, voice);
    choice("Wrist · " + state(wrist), button => {
      if (!wrist && !hasBand()) {
        $("hint").textContent = "No wrist sensor. Use Zoom in the menu.";
        return;
      }
      wrist = !wrist;
      button.textContent = "Wrist · " + state(wrist);
      button.setAttribute("aria-pressed", wrist);
      $("hint").textContent = wrist ? "Resume and hold still for 2 seconds. Twist your wrist to zoom." : "Wrist zoom off";
    }, wrist);
    choice("Resume", resume);
    $("hint").textContent = "Speak game alerts or twist your Neural Band wrist to change zoom.";
  }
  const index = name === "menu" ? {maps: 3, options: 4, guide: 5}[previous] : 0;
  const choices = $("choices");
  choices.querySelectorAll("button")[index || 0].focus({preventScroll: true});
  choices.scrollTop = 0;
  if (name === "guide") $("hint").textContent = "Back for menu · Select to resume";
}

// Don't let holding Select to open a panel also activate its first item.
$("panel").onkeydown = event => {
  if (event.key === "Enter" && event.repeat) event.preventDefault();
};
// Keep the first directional gesture even during a cold download.
window.addEventListener("keydown", event => {
  if (screen !== "loading" || event.repeat || document.hidden) return;
  const key = event.key || event.code;
  if (Object.hasOwn(directions, key)) {
    firstSwipe = directions[key];
    event.preventDefault();
  }
});
$("board").onclick = () => openPanel("menu");
$("board").onkeydown = event => {
  const key = event.key || event.code;
  if (!Object.hasOwn(directions, key) && key !== "Enter") return;
  event.preventDefault();
  if (event.repeat || document.hidden) return;
  if (key === "Enter") openPanel("menu");
  else move(...directions[key]);
};

// Optional phone preview. Keep wearable input in discrete swipe/select mode.
let pointer, dragged;
$("board").onpointerdown = e => {
  if (!e.isPrimary) return;
  $("board").setPointerCapture(e.pointerId);
  pointer = e;
  dragged = false;
};
$("board").onpointercancel = () => { pointer = null; };
$("board").onpointerup = e => {
  if (pointer?.pointerId !== e.pointerId) return;
  const x = e.clientX - pointer.clientX, y = e.clientY - pointer.clientY;
  pointer = null;
  if (Math.max(Math.abs(x), Math.abs(y)) < 20) return;
  dragged = true;
  if (Math.abs(x) > Math.abs(y)) move(Math.sign(x), 0);
  else move(0, Math.sign(y));
};
$("board").addEventListener("click", e => {
  if (dragged && e.detail) e.stopImmediatePropagation();
  dragged = false;
}, true);

window.onpopstate = event => {
  if (screen === "loading" || screen === "error") return;
  if (nextMap) {
    const map = nextMap;
    nextMap = null;
    start(map);
  } else show(event.state?.name ?? "play");
};
window.onresize = () => { redraw(); scene?.gridvail.wake?.(); };
document.onvisibilitychange = () => {
  syncWrist();
  if (document.hidden) speech?.cancel();
  redraw();
};
window.onpagehide = () => stopWrist?.();

async function boot() {
  history.replaceState({name: "play"}, "");
  start(checkpoint, true);
  try {
    if ("SpeechSynthesisUtterance" in window) speech = window.speechSynthesis;
  } catch { /* Silent mode. */ }
  // Some hosts expose these APIs but deny access at runtime.
  if (navigator.getBattery) Promise.resolve().then(() => navigator.getBattery()).then(battery => {
    function update() {
      $("battery").textContent = (battery.charging ? "Charging " : "") + Math.round(battery.level * 100) + "%";
    }
    update();
    battery.addEventListener("levelchange", update);
    battery.addEventListener("chargingchange", update);
  }).catch(() => {});
}
boot().catch(fail);
