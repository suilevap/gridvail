# PavEcsGame Lite Bevy Port

Bevy 0.19.1 Rust port of [PavEcsGame](https://github.com/suilevap/PavEcsGame),
commit `bc0b449` — specifically **PavEcsLiteGame**, the latest and most
complete variant (the legacy `PavEcsGame` demo is intentionally not the
target). Designed against `PavEcsGame_Rust_Bevy_migration_plan.md`, kept
next to this file.

## What is ported

- Six entity types from map glyphs: wall `X`, player `p`, enemy `e`,
  electricity `~`, light `i`, acid `%` (all five maps + four rule files
  ship under `assets/`; `map1.txt` loads at startup).
- Turn/token pipeline: each frame runs turn, simulation, animation, then
  rendering. Once every token is spent, the next turn starts when every
  unfinished animation (not just the player's) is within
  `TurnPacing::animation_lead` (20ms) of finishing, so an object moved in
  one turn arrives before it can move again, and held movement follows the
  animation. Decorations bound to an actor and objects marked
  `NonBlockingAnimation` never hold turns. Without an animation step
  (headless runs, the agent API without a window, tests) or with the `snap`
  style there is no delay at all. Idle turns advance after 1s. Recharges
  assign, never add. Keyboard and enemy commands remain token-gated.
- Two-phase movement resolution with the original conservative contract:
  swaps blocked, entering a vacated cell blocked in the same pass, one
  winner per cell in stable creation order, collisions recorded (the Lite
  container has no collision consumer — same as the original).
- Doors and keys (an addition, not in the original): `k` places a key
  (`♀`) and `D` a door (`+`). The player and enemies pick up every item on a
  cell they enter. Walking into a closed door while carrying a key opens it
  (`'`, no longer blocking movement or sight) and uses the key up. An actor
  that is destroyed drops everything it carries on its cell. `map1` has a
  key near the start, a door to a closet holding a second key, and another
  door further on. The HUD and the agent API's `player.keys` count the keys
  the player holds.
- Pathfinding (an addition): the workspace crate `crates/gridvail-path`
  (no dependencies) runs A* over any graph (a `Space`; a 4-connected grid is
  built in behind the default `grid` feature) with pluggable `Rules`. Rules price or forbid each
  step and may carry a small state, such as doors passed; the search keeps one
  layer of cells per state, so the same cell reached with a different state is
  searched separately; a rule may declare which states dominate others (more
  keys left beats fewer) so dominated arrivals are skipped. Rules may add
  jumps (teleports, ladders), searched by cost alone since they break
  distance estimates. Rules combine as tuples, and costs may be `Lex` pairs
  ("fewest doors, then shortest"). Besides the cheapest path, one search can
  stream the cheapest path for each other state the goal is reachable in, in
  order of cost: with doors counted, the way through the door and the long
  way round. `PathSearch` reuses its memory, so warmed-up searches allocate
  nothing. `navigation::NavMap` snapshots walls and closed
  doors, rebuilt only when static blockers change, and `navigation::Terrain`
  is the base rule (walls block; closed doors block or cost extra). Searches
  do not wrap around the map edges.
- Enemies decide with [FlatBT](https://github.com/suilevap/flatbt) behavior
  trees and walk along planned paths (a deviation: the original random-walks
  them one step at a time). Unaware, they stroll to nearby cells and rest. On
  spotting the player in their own field of view (the player's FOV, radius
  8) they freeze for a beat (a yellow `!`), then hunt and attack, search
  where it was last seen, and give up when it gets away. Hunters (`h` on a
  map) follow an `Order` (for now, the player's cell) with flatbt's goal
  stack, fetching a key when a locked door is the only way: walking away
  from the goal if that is where the key is, and one key per door. `GetKey`
  (any key) tries `FetchKey` (one key) for each key it knows of, nearest
  first, and fails only when all have. A tree picks a
  target into a `scope!` local, asks the path service for a path to it (a
  flatbt-bevy `Promise`, a plain future, waited on with the generic
  flatbt `await_future` node, which writes the answer into another local),
  then reports `EnemyAct::Move(mood, path)`, which `ai::carry_out` turns
  into a step a turn. While the path is on its way the enemy thinks (`?`).
  How the service runs its work is its own business, not the tree's: paths
  are planned on the async compute pool, so a slow plan never costs a
  frame, and tests run them inline (deterministic). Locomotion (`locomotion/`) walks any actor to its
  `Destination`: it plans with the navigation planner using the actor's
  `TraversalPrefs` (what a closed door costs it, or that doors block), takes
  one step per action, and reports the outcome in `PathFollow::status`
  (walking, arrived, unreachable, or blocked after three failed steps); it
  never changes the destination. The AI (`ai/`) decides: wanderers pick a
  random floor cell, and a new one once a walk ends, and `DoorPolicy` prices
  doors by the keys held, more for the last key (one key 20 steps of detour,
  two 10, ten 2; no key, doors block). Enemies also pay a small
  `TraversalPrefs::crowd_cost` for cells other actors stand on, so they route
  around each other instead of queueing. Planning memory is sized to the
  map, so steady turns stay allocation-free.
- Combat (an addition, a first playable cut; the design and what comes
  next are in `COMBAT.md`). Every move is read from where the player
  faces (the marker beside the `@`): forward, left, right or back. Each
  has an attack, which plays when one of its cells holds an enemy;
  otherwise the move is a plain step, which turns the player to face it.
  Every move moves you; the attack is what you hit on the way, and a
  blow carries your step. With the blade, forward **lunges** at what is
  ahead (it is knocked two cells on, you take its cell), left or right
  **sweeps** round from ahead to that side, stepping and turning you that
  way (what is ahead is swept two cells aside, what is beside swept out
  of your way), and back **backs off** from what is ahead (a step back,
  still facing it). A sweep hits everything in its cells. A hit
  does 1, 1 more on an enemy that has not noticed you or is on its `!`
  beat (a critical hit). A knocked enemy whose way is blocked stays put,
  and it and whatever blocked it take 1 more (an impact). Enemies next to
  the player wind up their weapon: for a turn the cells it will strike
  are marked (whatever stands there drawn red, a red `×` on empty floor),
  then it lands on whoever is there then, other enemies included. The
  strike is aimed from its wielder, so knocking the enemy moves it. Each
  weapon strikes its own pattern, and the pattern decides which answer is
  safe: a guard's (`e`) sweep covers the row in front, so stepping aside
  is no escape, but a lunge (it flies two cells on) or backing off
  leaves it; a
  spearman's (`s`) spear
  reaches two cells ahead, so stepping back is no escape; a reaper's
  (`r`) scythe, a glaiver's (`g`) glaive and a flailer's (`f`) flail are
  lopsided, each safe only from one side. An enemy strikes not only at a
  player in reach but at the step that would bring it in, then comes
  closer if that was a feint. Who is who is
  data, one file per thing: kinds of actor in `assets/actors` (their map
  glyph, any lowercase letter without a meaning of its own, behaviour,
  hit points and weapon or fighting style), weapons in `assets/weapons`
  (each pattern drawn as art) and fighting styles in `assets/styles`.
  Fights show swing streaks, blood and slams, each a file in
  `assets/effects`. The build names each file by a generated id
  (`assets/weapons/sweep.ron` is `Sweep`), which data uses to name
  another (`weapon: Sweep`), so a new one needs no code. The
  player going down plays the map again. `arena.txt` is a map to try it
  in. `--turn SECONDS` sets how long a turn waits for the player (1 by
  default), `--hp` the player's hit points, `--enemy-hp` everyone else's,
  `--ready SECONDS` how long the turn waits while the player aims an
  attack by holding it (3 by default; 0 makes attacks on the press).
  `--slomo FACTOR` runs the whole game that many times slower, to watch a
  fight's choreography.
- Player-bound `i` direction marker via relative position + rotation.
- Wall autotiling from `wall_rule.txt`, direction glyphs from the three
  direction rules (the file's Y-down inversion is inherited verbatim).
- Interval-based fractional FOV with obstacle caching, player
  Visible/Known layers (threshold 0.1, Known persists).
- CPU lightmaps: static layer with dirty-flag rebuild + dynamic layer,
  `(1 - sqD/radiusSq)` falloff and 255 saturation. Each cell keeps a level
  per kind of light (fire, electricity, acid, plain), summing every light of
  that kind, instead of the original's brighter-kind-wins. Each kind has a
  smooth colour gradient baked into a 256-entry lookup table, in place of
  the original's stepped console-colour palettes; a cell's colour reads
  every kind's gradient at the cell's total light and mixes them by each
  kind's share.
- Portals (an addition, in progress, see `PORTALS.md`): digits `1`-`9` in
  a map are portal walls, and the two walls with the same digit are paired.
  Seen from the floor in front of it, a portal wall shows what lies beyond
  the other one, through any number of portals; cells seen through a
  portal are not remembered. Walking into it comes out of the other one,
  with the step animated straight through. The `portals.txt` map has two
  rooms joined only by portals, a portal that leads from a room back
  into itself, and two that turn the view (a quarter and a half turn):
  walking through one turns the camera with the player, so the picture
  never jumps and arrow keys keep their screen directions. With
  `--portal-view north` (or `N`, or the Esc settings menu, in game) the
  view then eases back so
  north stays up. The drawn frame is a window of its own size that follows
  the player (`FrameSize`), independent of the map's size and grown to
  cover the window at any zoom and turn. A portal shows as a magenta `░`
  where the view passes through it (its threshold), and a portal's wall
  seen from behind or side-on is magenta too (dark magenta when
  remembered). The 3D renderer does not show portals yet.
- Rooms that change shape (an addition, in progress): `_` in a map is a
  pressure plate, and `@room <x> <y>` blocks after the map give other
  layouts of a rectangle of it (`X` wall, anything else floor). Plates are
  a stand-in trigger for trying rooms out until a trigger/action system,
  where switching a room is one kind of action, replaces them. Stepping
  onto a plate switches every room to its next layout, cycling back to the
  map's own: walls the new layout lacks go, the ones it adds come, and the
  walls around them join up again. Sight, light and paths follow at once.
  A room waits while anything stands where a new wall goes. The switch
  happens in the world at once and is shown over a moment, and the next
  turn waits for it. How the walls get there is a replaceable strategy, a
  room planner. Every wall slides from one cell to another; a new wall
  rises out of the floor where its slide starts and a wall that goes
  sinks into it where its slide ends (they fade in and out in the text
  view), which can be anywhere, even inside another wall. Rising or
  sinking in place is a slide of no length. `lines`
  slides a wall when a cell the layout loses and one it gains are in the
  same row or column with empty floor between them (it glides across), or
  with wall in both layouts between them (the stretch shifts one cell, as
  a gap moving along a wall), and raises and sinks the rest;
  `along-walls`, the default, keeps walls to the walls they are part of: a lost cell and
  a gained one are joined by the path crossing the fewest floor cells, then
  the shortest, where walls shift one cell each through cells that are
  wall in both layouts (around corners too) and glide across floor in
  straight runs. A path through walls always wins; with none, walls shift
  as far as they can along their wall and then cross the floor, so in a
  room inside a room the inner walls stay inner and the outer ones outer
  (paths come from the game's pathfinding, `gridvail-path`, a floor run
  being a jump); `rise-sink`
  only raises and sinks. `@room <x> <y> <planner>` picks a room's planner,
  so strategies can be compared side by side in one map, and
  `--room-planner NAME` picks the one for rooms that name none. Code adds
  its own with `RoomPlanners::add` (see `simulation/room_plans/`). In
  `rooms.txt` the room's walls slide to move its gaps, and pillars rise in
  its corners. `=` in a map is a rail in the floor and `#` a wall standing
  on one. Rails lie flat, drawn dimmed with the same wall rule, joined to
  the rails beside them, so they make corners, T-junctions and crossings
  the way walls do. `along-walls` counts floor reached along rails apart,
  so where walls must cross the floor they glide along rails rather than
  off them, even the longer way. Over bare floor a wall glides straight;
  on rails it follows them, turning at a rail onto any rail beside it.
  In `bends.txt` pillars ride a rail loop round its corners and
  one winds down an S of rail. In `rails.txt` one plate switches two rooms
  alike, but for the rails in the top one: its pillars ride them, while
  the bare room's go the short way across. In `rebuild.txt` a whole hall rebuilds
  itself: its partitions ride rails along every other row through three
  layouts (three rooms, one wide hall, two halves back to back), each
  wall sliding all the way.
- Exits and loading another map while playing (an addition): `>` in a map
  is an exit, and `@next <map>` after the map names the bundled map its
  exits lead to (a map with exits must have one). Stepping onto an exit
  leaves for that map at once, so a held key does not run over it.
  `map1`, `map2` and `map3` lead from one to the next and round. `[` and
  `]` also play the previous and next bundled map (keyboard only). Code
  asks for any map with the `LoadMap` message. The level goes (everything on the map, what its actors carry,
  its rooms) and the player carries over with what they carry to the new
  map's start, or stays where they were if it has none; they remember
  nothing of the new map yet, and it comes together from the walls of the
  one before, where they stood (see the intro below), while they wait.
  Maps of any size work.
- Intro (an addition): when the game starts, the map's walls come
  together from the game's title. The title (`assets/intro.txt`, walls as
  `X`; edit it to change the text) rises out of the floor around the
  player and stands for a moment, with only an oval around it in sight
  and the camera zoomed out on it. Then the oval narrows to a small circle
  around the player while the camera glides back to them, and only then
  do the map's own walls take over: it is a room switch covering the whole
  map, so its walls slide, rise and sink with the default room planner.
  The player's own sight comes back with the walls standing (what they
  saw across the open map before is forgotten), and the circle closes to
  nothing. Play starts once every wall has settled. A map too small for
  the title comes together from noise around the player. `--intro noise`
  always uses noise and `--intro off` skips it (`?intro=off` on the web);
  `--screenshot` and `--record` skip it unless `--intro` is given, so
  their walks start on time.
- Settings (an addition): Esc opens a small menu to choose how the view
  behaves through portals that turn (turn with the player or keep north
  up), when the compass shows (when the view is turned, always or off),
  the motion style, how walls stand (flat, stacked or leaning: see
  `--walls`) and how light is drawn (flat, smooth or glow: see `--light`).
  The compass in the bottom-right corner shows where the
  map's north, east, south and west lie on screen. While the menu is open,
  movement and camera keys wait.
- Height (an addition): with `--walls stacked` or `leaning`, objects stand
  up off the floor, their glyphs extruded up the screen. How tall each
  glyph stands is set in `assets/rules/statures.txt` (walls and closed
  doors by default; any glyph can be listed), and a `Stature` component
  gives one object its own height.
- Light effects (an addition, `--light`): with `smooth`, light blends
  between cells across standing walls, pixel by pixel, instead of one
  colour a cell, and fades from one turn's light to the next over about a
  step's move instead of jumping; with `glow` (the default) the brightest light also blooms,
  and the air glows with the light it passes through, a haze rising toward
  the viewer like the walls do. `flat` draws every cell in its own light.
- Enemies through portals (an addition, opt-in with `--enemy-portals`):
  enemies plan paths through portals too, with an A* estimate that knows
  the portals, so searches stay narrow.
- Seeing and lighting through portals (an addition): every field of view
  goes through portals, as the player's does, so enemies notice the player
  through a portal and lamps light the far side of one, fading with the
  distance the light travelled.
- A view camera (an addition): both renderers draw through a
  renderer-neutral `ViewCamera` (centre, rotation, zoom, offset) that a
  camera operator keeps on the player's animated position, so the world
  glides past as they move. Q/E turn the view a quarter turn and Z/X zoom,
  both eased. While turning, the text view rotates as one picture, glyphs
  included; at rest it is upright again, with wall shapes and facing markers
  drawn turned so they keep matching the map. Arrow keys follow the turned
  view, as pressed: a key held while the view turns keeps walking the way
  it meant when pressed (`MoveIntent`), until it is let go or another is
  pressed. `PORTALS.md`
  describes the portal view built on it.
- Renderer-neutral frame composition with depth merge, hex fill, `?` unknown
  borders, and previous-frame diffing. The default `TextRendererPlugin`
  writes changed cells onto one `Text2d` entity each. The optional hybrid
  renderer replaces walls with shared, extruded 3D autotile meshes and dots
  with light-mapped floor tiles while leaving actors and UI as text.

## Deliberate deviations (all commented at the site)

- One Bevy `World` + resources instead of `EcsUniverse` type-worlds.
- `TileSystem` computes masks two-phased; the original mutates neighbour
  masks mid-iteration and drops links asymmetrically.
- FOV caches key on a static-blocker revision, so changing walls invalidates
  shadows while moving actors do not invalidate every light and sensor.
- FOV output clamps floating-point roundoff to `[0, 1]`; circular shadow
  intervals are enabled through both constructors, including Bevy defaults.
- Bound decorations update after collision resolution, eliminating the
  reference's one-pass visual lag.
- Turn phase uses remaining executable work instead of the reference's
  per-system work flags. Tokenless commands never block fresh input.
- The static-light XOR version counter is an explicit dirty flag; source
  removal, FOV changes, and brightness/type edits invalidate the layer.
- The player has no direction tile (its Lite rule name is null, which
  throws in the original rule dictionary); the classic `@` stays.
- Keyboard input is read once per frame and dropped outside `TickUpdate`.
- Shared seeded RNG replaces the shared `Random(42)` (same sharing
  semantics; C# and Rust streams differ anyway).

## Layout

```text
src/lib.rs                 library root and public layers
src/main.rs                renderer selection, window, and screenshot harness
src/agent_api/             optional Bevy Remote control and state API
src/app/mod.rs             game plugin composition and phase ordering
src/app/map.rs             selected map, rules, and initial entity bundles
src/schedule.rs            shared startup and update phase contract
src/foundation/fov.rs      engine-independent interval FOV, also through portals
src/foundation/portal.rs   rigid grid transforms and portal faces
src/content/               map and symbol-rule parsers
src/debug_ui.rs             optional FPS and runtime performance panel
src/model/                 ECS data split by gameplay domain
src/simulation/            simulation plugin; control, motion, resolution, tiles
src/vision/                vision plugin; FOV cache and player visibility
src/navigation/            nav map snapshot, game rules and planner for pathfinding
src/ai/                    enemy decisions: behavior trees (FlatBT), wander goals, door prices
src/combat/                maneuvers, weapons and their strikes, hits into damage
src/damage/                health and death, whatever deals the damage
src/locomotion/            walking actors to their destination along planned paths
crates/gridvail-path/      grid pathfinding crate (A*, per-state paths, no deps)
src/lighting/              light math and light colour gradients
src/presentation/          renderer-neutral lighting and frame composition
src/rendering/             swappable Text2d and extruded-wall output plugins
tests/full_map.rs  headless map1 boot + settle integration test
tests/gameplay.rs  timed input, movement, collision, and vision regressions
tests/enemy_behavior.rs  enemy behavior-tree scenarios on small ASCII maps
tests/combat.rs  attacks by facing, walks, impacts, criticals, strike patterns on small maps
tests/allocations.rs  warmed Bevy baseline + full-turn allocation regression
tests/reference_parity.rs  independent C# FOV/light fixtures
tools/generate_reference.py  regenerate fixtures from the pinned checkout
assets/maps/       map1/2/3, map1_test, lightTest
assets/rules/      wall + three direction rules, statures, fight timings
assets/actors/     kinds of actor, one file each (weapons/, styles/, effects/ too)
assets/fonts/      Unscii-8 square pixel font (public domain)
assets/shaders/    world-space procedural 3D surface material
```

See [ARCHITECTURE.md](ARCHITECTURE.md) for layer boundaries, dependency
direction, and where new foundational versus game-specific code belongs.

## Sprite art direction

See [SPRITE_ART_GUIDE.md](SPRITE_ART_GUIDE.md) for the player/enemy visual brief,
four-direction sheet conventions, reusable generation prompt and production
cleanup checks.

## Run and verify

```sh
cargo run    # arrows or WASD to step the @ player
cargo run -- --renderer 3d-walls  # perspective 3D walls, text actors and HUD
cargo run -- --motion overshoot   # motion style; M cycles it in game
cargo run -- --map assets/maps/arena.txt   # combat: move into an enemy to lunge, sweep or back off; Space cancels
cargo run -- --map assets/maps/arena.txt --turn 1.5 --hp 1  # a slower turn, one hit to go down
cargo run -- --map assets/maps/arena.txt --slomo 4 --hp 9 --enemy-hp 9  # watch blows land, slowly
cargo run -- --map assets/maps/portals.txt  # two rooms joined only by portals
cargo run -- --map assets/maps/portals.txt --enemy-portals  # enemies walk through portals too
cargo run -- --map assets/maps/portals.txt --portal-view north  # keep north up through turning portals
cargo run -- --map assets/maps/rooms.txt  # a pressure plate switches a room's layout
cargo run -- --map assets/maps/rails.txt --reveal  # walls riding rails, beside a room without
cargo run -- --map assets/maps/rebuild.txt --walls leaning  # a hall rebuilding itself on rails
cargo run -- --map assets/maps/bends.txt --walls leaning  # walls riding rails round corners
cargo run -- --map assets/maps/rooms.txt --room-planner lines  # the same room, walls sliding along rows and columns, across the floor too
cargo run -- --map assets/maps/rooms.txt --room-planner rise-sink  # the same room, walls only rising and sinking
cargo run -- --intro noise   # the map comes together from noise instead of the title
cargo run -- --compass always   # compass: when-turned (default), always or off
cargo run -- --walls leaning    # walls with height: flat (default), stacked or leaning
cargo run -- --light smooth     # light: flat, smooth or glow (default; bloom and haze)
cargo test --workspace   # 404 tests, including allocation and independent C# comparisons
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check
ENEMY_TRACE=1 cargo test --test enemy_behavior -- --nocapture --test-threads=1
```

The last command prints each enemy scenario turn by turn: `!` alert, `H`
hunting, `A` attacking, `S` searching, `p` patrolling, `z` resting, `g`
going to an order, `f` fetching a key, `?` waiting for a path, `k` a key,
`+`/`'` a closed/open door.

Every object glides when it moves (`animation::ObjectAnimationPlugin`,
independent of the renderer): actors, and equally walls or decor that a
level moves, by any number of cells at once. A longer move takes
proportionally longer at the same speed; only a move across the wrapping
map edge teleports. Each animation is a `Move`: start and end (possibly the
same cell), a `Path` (straight, an out-and-back excursion, a sideways arc,
or a Hermite curve), its timing, and secondary motion such as a hop per
cell. Walking into a wall plays an excursion toward it and back, taking one
step's time, and animations pace the turns (see above).

`--motion` picks the style. The default, `locomotion`, gives each move
`step` (0.12s) per cell along a Hermite curve: the first step after a pause
starts slowly, a straight run flows at constant speed and gains momentum,
turns keep part of it, and stopping after a run coasts past the last cell
and settles back. Each cell crossed also hops slightly (`bob`), shown as a
lift up the screen or off the floor in the 3D view. The others are
`ease-out`, `linear`, `ease-in-out`, `overshoot`, and `snap`. `M` cycles the
styles at runtime. Code can insert a custom `animation::MotionStyle` before
adding `ObjectAnimationPlugin`; an `ObjectMotion` component overrides the
style for one entity, and a `MovePath` component gives its cell moves
another path (an arc, say). Children bound to an object (`BoundTo`, such as
the player's direction marker) ride on their parent's animation, hop
included: they animate their offset from the parent with the same moves,
along an orbit around it, so a turn swings them around the parent along the
shorter arc.

The debug performance panel is visible by default and toggles with `F3`. It
shows smoothed FPS/frame time, process and system CPU/RAM, entity count, text
cells updated by the renderer, and whether unfinished animations still hold
the next turn.

Note: if your cargo home is not writable, point it somewhere writable,
e.g. `CARGO_HOME=/tmp/cargo-home cargo run`.


The window uses a bundled Unicode font, console-shaped cells, and a camera
that fits the full map when resized. Capture the actual rendered window:

```sh
cargo run -- --screenshot screenshots/bevy-map1.png
cargo run -- --renderer 3d-walls --screenshot screenshots/bevy-map1-3d.png
cargo run -- --screenshot screenshots/bevy-explored.png --walk LLLUUURRRRRRRDDDDDDDDDDDDDDD
cargo run -- --record recordings/walk --walk "LLLLL.......RRRRUU......"
```

`--record DIR` saves every frame after warm-up as `DIR/frame_NNNNN.png`
(fixed 16 ms timestep) plus `DIR/trace.csv` with the player's logical cell,
drawn position, and the view camera's centre, rotation and zoom per frame, then exits. Its `--walk` holds each arrow key
for 8 frames, like a player holding the key, taps the camera keys `Q`/`E`
(turn) and `Z`/`X` (zoom) and the map keys `[`/`]` once, and `.` releases;
turn into a
video with, for example,
`ffmpeg -framerate 60 -i DIR/frame_%05d.png -pix_fmt yuv420p walk.mp4`.

`--map FILE` plays another map instead of the bundled one, and `--reveal`
shows the whole map rather than what the player sees, for recording what
enemies do out of sight. The hunter demo, a hunter fetching keys for two
doors:

```sh
cargo run -- --map assets/maps/hunter_keys.txt --reveal
cargo run --release -- --map assets/maps/hunter_keys.txt --reveal \
  --record recordings/hunter --walk "$(printf 'LR%.0s' $(seq 40))"
```

`cargo run -- --map assets/maps/chasers.txt` plays three enemies chasing
the player, stepping around each other on the way.

Without a GPU, run it under `xvfb-run` with Mesa's software Vulkan
(`mesa-vulkan-drivers`, `VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.json`).

Screenshot mode uses deterministic 16ms frames, optionally replays `UDLR`
(and the camera keys `QEZX`) through the real keyboard system, saves a PNG, then exits. It requires GPU
and window-server access. Capture mode renders to a fixed 1100x700 offscreen
target, allows Bevy's render pipelines to warm up, and returns failure if
saving fails. Normal play uses Bevy's real clock and window target. Screenshots
are local artifacts and are excluded from Git.

The 3D backend creates 16 combined wall meshes (one per neighbour mask), one
floor mesh, and fixed shared materials. Wall entities share those handles,
allowing Bevy's renderer to batch and instance matching mesh/material pairs.
The floor shader samples a map-sized GPU texture generated from the existing
CPU light and visibility results. It reconstructs those square-grid samples as
a smooth field around jittered Voronoi sites. A low-frequency domain warp bends
the sampling field across several cells, while stable world-space noise softens
the explored boundary. This removes axis-aligned light regions without changing
simulation resolution. The texture buffer is reused and uploaded only when its
bytes change.
In this mode the perspective camera orbits the view camera's centre: `Q`/`E`
turn it a quarter turn and `Z`/`X` or the mouse wheel zoom, all eased by the
camera operator; projected text cells remain attached
to their positions on the 3D ground plane. Humanoid actors expand into small
multiline symbol billboards without spawning extra runtime entities; compact
environmental symbols remain single-line billboards to avoid crowding.

## Web build (WebAssembly)

The game also runs in the browser. `.github/workflows/pages.yml` builds it
on every push to `main` and publishes it to GitHub Pages, served from the
`gh-pages` branch (Settings → Pages → Source: Deploy from a branch,
`gh-pages`, `/ (root)`). Each pull request from this repository also gets a
preview at `https://suilevap.github.io/gridvail/pr/<number>/`, linked in a
comment on the pull request, rebuilt on every push to its branch, and removed
when the pull request closes. Previews are built from the branch's own
commit, not merged with `main`, so merge conflicts do not hold them up. Changes that only touch docs (`**.md`), `tests/`,
`tools/` or `.claude/` build nothing, and the `no-preview` label skips a
pull request's build. `gh-pages` is kept to a single commit. The page's bottom-right corner shows
the commit and UTC time of the build it serves ("dev" for a local build). To build locally:

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.128 --locked  # match Cargo.lock
cargo build --profile web --target wasm32-unknown-unknown
wasm-bindgen --no-typescript --target web --out-dir dist --out-name gridvail \
  target/wasm32-unknown-unknown/web/pav_ecs_game_bevy_port.wasm
cp web/index.html dist/ && mkdir -p dist/assets && cp -r assets/shaders dist/assets/
python3 -m http.server -d dist 8000
```

On touch screens, swipe to take a step and keep the finger down to keep
walking; slide it another way to turn (from wherever it is, the way it last moved). A swipe that would attack
strikes when the finger lifts: a quick flick strikes at once, and a finger
kept down aims, its cells marked cyan, with an arrow where each body
would be knocked to and a `╳` on what it would slam into, while the
turn waits; slide it aside
to aim another way, or to where it meets nothing to drop it (a key works
the same: held, it aims; let go, it strikes; Space drops it). Two fingers pinch to zoom,
and twisting them an eighth of a turn turns the view a quarter turn, like Q
and E; they never walk. The performance panel starts
hidden in the browser (F3 shows it). Touch controls live in `src/touch/`;
the HUD shows the hints for whichever input was used last.

Pass CLI options as URL parameters without `--`, for example:

```text
https://suilevap.github.io/gridvail/?motion=overshoot
https://suilevap.github.io/gridvail/?map=portals&portal-view=north&reveal
```

Supported parameters are `motion`, `map`, `reveal`, `portal-view`, `compass`,
`walls` and `enemy-portals`,
with the same values and defaults as the CLI. `reveal` accepts a bare flag,
`true`/`1`, or `false`/`0`. Options apply when the page loads.
Maps are discovered from `assets/maps/*.txt` and embedded at build time;
`map` accepts a stem, filename, or `assets/maps/` path. Arbitrary local files
and remote map URLs are unavailable. Native-only options (`renderer`,
`screenshot`, `record`, `walk`, `remote`, `remote-port`) and duplicate
supported parameters are rejected; unrelated parameters are ignored.

To keep the download small, the web build uses only the Bevy features the
text renderer needs and leaves out the 3D walls renderer, the agent API and
system diagnostics (see the target-specific `bevy` entry in `Cargo.toml`).

Run URL tests with `node --test web/options.test.mjs` (Node 22+), and shared
parser/map tests with `cargo test --bin pav_ecs_game_bevy_port`.

Declare new options in the `parse_options!` invocation in `Options::parse_with`:
use `value` for an option with a value, `flag` for a boolean, or `native` for
an operation unavailable in the browser. The macro generates the browser schema
from those same parser arms; there is no JavaScript option list to update.

## Meta Ray-Ban Display

Open `glasses/` on **Meta Ray-Ban Display** with web apps enabled.
The default glasses build runs Gridvail’s Rust simulation, animations,
particles and camera in WebAssembly. Canvas 2D draws the game’s glyphs and
the same bloom and haze used by the web game. It caches the glyphs, updates
the light texture only when needed and stops drawing when the action settles.
It requires no WebGL, streaming PC, camera, microphone or location access.

**Swipe during the title to play immediately.** The swipe also makes your
first move. Let the title play to see the original transition. Switching maps
from the menu goes straight to the new map.

For comparison, open `glasses/?renderer=webgl` to use the larger regular
browser renderer with the glasses controls. Only this option downloads and
caches the WebGL game. If a renderer fails, **Basic view** restarts the
current map with simpler graphics, north up and immediate turns. You can
also select it with `glasses/?renderer=basic`.

### Add the game

1. Update the glasses and Meta AI app. For developer testing, follow
   [Meta's setup and verification steps](https://wearables.developer.meta.com/docs/develop/webapps/setup/)
   for a verified developer and connected test account. To enable Developer
   Mode in Meta AI, tap **Settings → App Info → App version** five times and
   choose **Enable**.
2. In Meta AI, open **App Settings → Apps → Web Apps → Connect Web App**.
   Paste the public HTTPS address including the trailing slash and tap
   **Save**. For a PR preview, append `glasses/` to the preview link. After
   deployment to main the address is `https://suilevap.github.io/gridvail/glasses/`.
   Previews expire when their PR closes.
3. Alternatively, use **View on Glasses QR** in the
   [Meta Ray-Ban Display Simulator](https://wearables.developer.meta.com/docs/develop/webapps/test/)
   on the hosted glasses page. Look at the install QR with the glasses and
   confirm Gridvail. A QR of the plain HTTPS URL won't install it.
   Developer builds may be marked unverified.
4. Pin Gridvail from the glasses app grid. Launch online the first time.
   With service worker support, the app can reopen offline once caching
   finishes, subject to the device keeping the cache. If an existing install
   still shows the previous version, open it online, then fully close and
   reopen it to activate the new cache.

### Play

- Swipe in a direction on the Neural Band or use directional touchpad input.
  One swipe spends a turn. Attacks commit on swipe. Swipe in the direction
  you see on screen, including after the camera turns at a portal.
- The triangle beside `@` shows your facing. Step forward to lunge, sideways to
  sweep, or back to retreat from an enemy ahead. Leave cells marked with a
  red `×` before the next strike. Pick up keys (`♀`), walk into doors (`+`)
  and find the exit (`>`) to change dungeons. Purple `░` marks a portal.
  The board uses Gridvail’s Unscii-8 font, wall rules and per-cell lighting.
- Select (index pinch) opens the menu. Choose **Wait one turn**, zoom,
  or **Maps** to start a fresh map. Back closes one menu at a time. Reload
  restarts the last map from its beginning when storage is available.
- **Glasses** offers spoken alerts and optional Neural Band wrist zoom.
  After resuming, hold your forearm level and still for two seconds, then
  roll it about 45° to switch views. Return to neutral to switch back.
  The optional sensor runs only in visible gameplay, with permission, and
  re-centres on resume. The zoom button works without sensors.
- Desktop testing uses arrows and Enter on the board, Tab and Enter in
  menus (or run Chromium with `--enable-spatial-navigation`), and browser
  Back. Test at 600 × 600 and check contrast, gestures and optional features
  on the glasses in a stationary setting.

To build just this version with the web toolchain above, run
`web/build-glasses.sh` from the repository root on Linux, then
`node --test web/glasses.test.mjs`. Serve `dist/` and open `/glasses/`.
The script uses `wasm-opt` when available on PATH, as in the Pages workflow.
Include the hidden `.well-known/` directory when deploying the app icon.

## Agent runtime API

Start the game with Bevy Remote enabled on its loopback-only default address:

```sh
cargo run -- --remote                  # http://127.0.0.1:15702
cargo run -- --remote-port 15703       # choose another port
```

The server accepts JSON-RPC 2.0 POST requests. `gridvail/state` returns the
turn phase, whether input is currently accepted, player position, tokens,
hit points and the way they face (`player.facing`), every enemy (position, hit
points, the direction of a wound-up strike), the cells wound-up strikes will
land on (`strike_cells`), enemy/collision counts, and the exact composed
visual grid. `visual.rows`
contains Unicode glyph rows; `visual.colors` contains the matching colours as
`#rrggbb` strings.

```sh
curl http://127.0.0.1:15702 \
  -H 'content-type: application/json' \
  --data '{"jsonrpc":"2.0","id":1,"method":"gridvail/state"}'
```

`gridvail/move` accepts `up`, `down`, `left`, `right`, or `wait`. It returns
`{"accepted":true}` when queued, or `accepted:false` with a reason when the
simulation is busy, another command is pending, or the player has no token.
Accepted commands use the normal turn pipeline, so a move whose attack
meets an enemy attacks it, at once: an agent's moves are never held
first to be shown, as the player's are.

```sh
curl http://127.0.0.1:15702 \
  -H 'content-type: application/json' \
  --data '{"jsonrpc":"2.0","id":2,"method":"gridvail/move","params":{"direction":"right"}}'
```

The standard Bevy Remote methods remain available. Call `rpc.discover` to list
them alongside the Gridvail methods. The API plugin is not installed without a
remote flag, preserving the normal runtime allocation profile.

## Memory and steady-state allocation policy

The simulation follows the C# version's reuse-first design. The occupancy
map is a fixed dense array; movement claims, reservations, FOV rings, shadow
ranges, FOV results, visibility, light layers, render cells, and text strings
retain their capacity and are cleared or overwritten in place. Player and
enemy command/position state stays in stable ECS components, avoiding an
archetype move for every command and movement phase. Moving actors also leave
the static-blocker revision unchanged, so they do not trigger global FOV
recomputation.

Allocations are expected during startup, new entity/archetype creation, map
resizing, and destruction. Bevy 0.19's schedule executor makes a small fixed
number of allocations per `App::update()` even after warmup. The allocation
regression test measures that warmed framework envelope and verifies that a
forced player turn—movement, collision resolution, FOV, visibility, lighting,
frame composition, and changed-cell output—adds no allocations above the
corresponding steady frames. This is the practical Bevy equivalent of the C#
implementation's near-zero per-turn heap policy.

See [the comparison report](REFERENCE_COMPARISON.md) for what was verified
against upstream and what intentionally differs. Regenerate the C# fixtures
with .NET 10 and a clean checkout at the pinned commit:

```sh
python3 tools/generate_reference.py /path/to/PavEcsGame
```
