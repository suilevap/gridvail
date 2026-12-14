// Run with Node 22+ after web/build-glasses.sh, against the release WASM.
import {test} from "node:test";
import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import init, {Dungeon, maps} from "../dist/glasses/dungeon.js";
import {roll} from "./glasses/wrist.js";

await init({module_or_path: readFileSync(new URL("../dist/glasses/dungeon_bg.wasm", import.meta.url))});
const frame = game => JSON.parse(game.frame());

function walk(game, steps) {
  const directions = {U: [0,-1], D: [0,1], L: [-1,0], R: [1,0], W: [0,0]};
  for (const step of steps) game.step(...directions[step]);
  return frame(game);
}

test("every offered map has a player and accepts input", () => {
  for (const map of maps()) {
    const game = new Dungeon(map);
    const f = walk(game, "W");
    assert.equal(f.map, map);
    assert.ok(f.tiles.some(t => !t.x && !t.y && t.glyph === "@"));
    game.free();
  }
});

test("glasses keep the game font, connected walls, light levels and direction rules", () => {
  const font = readFileSync(new URL("../assets/fonts/unscii-8.ttf", import.meta.url));
  assert.deepEqual(readFileSync(new URL("../dist/glasses/unscii-8.ttf", import.meta.url)), font);
  const game = new Dungeon("map1");
  const f = frame(game);
  assert.equal(f.marker, "▲");
  assert.equal(walk(game, "L").marker, "◄");
  assert.ok(f.tiles.some(t => t.glyph === "═"));
  assert.ok(f.tiles.some(t => t.glyph === "║"));
  const shades = new Set(f.tiles.filter(t => t.glyph === ".").map(t => t.color));
  assert.ok(shades.size > 1);
  game.free();
});

test("one gesture, one turn, with the key still visible under the facing marker", () => {
  const game = new Dungeon("map1");
  assert.throws(() => game.step(1, 1));
  assert.deepEqual(walk(game, "L").position, [7, 5]);
  assert.ok(walk(game, "LLLLUU").tiles.some(t => t.glyph === "♀" && t.y === -1));
  assert.equal(walk(game, "U").keys, 1);
  assert.equal(walk(game, "R".repeat(21) + "DDD").map, "map2");
  assert.deepEqual(walk(game, "R").position, [12, 5]);
  game.free();
});

test("walking into a locked door spends the key and opens the path", () => {
  const game = new Dungeon("map1");
  const f = walk(game, "LLLLLUUU" + "R".repeat(15) + "DD");
  assert.equal(f.keys, 0);
  assert.ok(f.tiles.some(t => t.glyph === "'" && t.x === 0 && t.y === 1));
  assert.deepEqual(walk(game, "D").position, [18, 4]);
  game.free();
});

test("portal movement and combat use the game simulation", () => {
  const portal = new Dungeon("portals");
  assert.deepEqual(walk(portal, "RRRRRRR").position, [39, 16]);
  portal.free();
  const game = new Dungeon("chasers");
  const aimed = walk(game, "WWWWWW");
  assert.ok(aimed.tiles.some(t => t.strike && t.glyph === "×"));
  assert.ok(aimed.tiles.some(t => t.strike && !t.x && !t.y && t.glyph === "@"));
  assert.ok(walk(game, "R").hit);
  game.free();
});

test("defeat resolves the restart before accepting another move", () => {
  const game = new Dungeon("chasers");
  const f = walk(game, "WWWWWWWW");
  assert.ok(f.defeated);
  assert.equal(f.hp, f.max_hp);
  assert.deepEqual(walk(game, "R").position, [4, 2]);
  game.free();
});

test("wrist roll supports either quaternion order and rejects vertical forearms", () => {
  const h = Math.SQRT1_2;
  assert.equal(roll([1,0,0,0]), 0);
  assert.equal(roll([h,0,h,0]), roll([0,h,0,h], "xyzw"));
  assert.equal(roll([h,h,0,0]), null);
  assert.equal(roll(null), null);
});

test("the offline build includes the full scene, WebGL binary and both generated JS modules", async () => {
  const root = new URL("../dist/glasses/", import.meta.url);
  const worker = readFileSync(new URL("sw.js", root), "utf8");
  const bindings = readFileSync(new URL("full/gridvail.js", root), "utf8");
  assert.ok(worker.includes('"./scene.html"'));
  assert.ok(worker.includes('"./full/gridvail_bg.wasm"'));
  assert.ok(bindings.includes("wake_display"));
  for (const name of ["options", "display"]) {
    const path = bindings.match(new RegExp("snippets/[^/]+/web/" + name + "\\.mjs"))?.[0];
    assert.ok(path, name + " module missing");
    assert.ok(worker.includes('"./full/' + path + '"'), name + " unavailable offline");
    assert.ok(readFileSync(new URL("full/" + path, root)).length);
  }
});

test("the web build only consumes gestures when launched by the glasses page", async () => {
  globalThis.window = {frameElement: null};
  try {
    const ordinary = await import("./display.mjs?ordinary");
    assert.equal(ordinary.has_display_host(), false);
    const host = {wide: true, paused: false, moves: [2, 5],
      started(list) { this.maps = list; }, status(report) { this.result = report; }};
    window.frameElement = {gridvail: host};
    const display = await import("./display.mjs?wearable");
    assert.ok(display.has_display_host());
    display.display_started('["map1"]');
    assert.deepEqual(host.maps, ["map1"]);
    assert.equal(display.display_wide(), true);
    assert.equal(display.display_input(), 2);
    display.display_status('{"position":[9,5]}');
    assert.deepEqual(host.result.position, [9, 5]);
    assert.equal(display.display_input(), 5);
    assert.equal(display.display_input(), 0);
    host.paused = true;
    assert.equal(display.display_paused(), true);
  } finally {
    delete globalThis.window;
  }
});
