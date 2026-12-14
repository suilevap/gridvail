//! A turn-driven WebAssembly host. The game owns simulation and visibility.
//! The page draws the animated scene or requests a settled turn in basic mode.
#![cfg(target_family = "wasm")]

use std::time::Duration;

use bevy::{prelude::*, time::TimeUpdateStrategy};
use pav_ecs_game_bevy_port::{
    app::{bundled_map, CurrentMap, GamePlugin, LoadMap, MapText, BUNDLED_MAPS},
    content::map::{parse_map, SpawnKind},
    lighting::WHITE,
    model::*,
    schedule::StartupPhase,
    service::Services,
    simulation::Rules,
};
use serde::Serialize;
use wasm_bindgen::prelude::*;

mod animated;

const SIDE: i32 = 19;

#[wasm_bindgen]
pub fn maps() -> Vec<String> {
    BUNDLED_MAPS
        .iter()
        .filter(|(_, text)| {
            parse_map(text)
                .2
                .iter()
                .any(|c| c.kind == SpawnKind::Player)
        })
        .map(|(name, _)| name.to_string())
        .collect()
}

#[wasm_bindgen]
pub struct Dungeon {
    app: App,
    player: Entity,
    hit: bool,
    defeated: bool,
}

// Draw the player's triangle separately so it can't hide a key or exit.
fn hide_marker(
    mut commands: Commands,
    markers: Query<(Entity, &BoundTo)>,
    players: Query<(), With<Player>>,
) {
    for (marker, bound) in &markers {
        if players.contains(bound.parent) {
            commands.entity(marker).remove::<Glyph>();
        }
    }
}

#[wasm_bindgen]
impl Dungeon {
    #[wasm_bindgen(constructor)]
    pub fn new(map: &str) -> Result<Dungeon, JsError> {
        let mut game = Self::build(map, |app| {
            app.add_systems(Startup, hide_marker.after(StartupPhase::Content));
        })?;
        game.settle()?;
        Ok(game)
    }

    /// One cardinal step, or (0, 0) to spend a turn waiting. Like the agent
    /// API, commit a move immediately, even for attacks normally aimed on hold.
    pub fn step(&mut self, dx: i32, dy: i32) -> Result<(), JsError> {
        if dx.unsigned_abs().saturating_add(dy.unsigned_abs()) > 1 {
            return Err(JsError::new("Invalid direction"));
        }
        self.command(IVec2::new(dx, dy));
        self.app.update();
        self.settle()
    }

    pub fn frame(&self) -> String {
        let world = self.app.world();
        let player = world.entity(self.player);
        let text = world.resource::<CurrentMap>().text;
        let map = BUNDLED_MAPS.iter().find(|(_, t)| *t == text).unwrap().0;
        let pos = player.get::<Pos>().unwrap().0;
        let keys = player
            .get::<Inventory>()
            .unwrap()
            .0
            .iter()
            .filter(|&&e| world.get::<Key>(e).is_some())
            .count();
        let facing = player.get::<Facing>().unwrap().0;
        let frame = Frame {
            map,
            position: pos.to_array(),
            facing: facing.to_array(),
            marker: world
                .resource::<Rules>()
                .triangle
                .symbol(Direction::of(facing)),
            hp: player.get::<Health>().unwrap().hp,
            max_hp: player.get::<Health>().unwrap().max,
            hit: self.hit,
            defeated: self.defeated,
            keys,
            tiles: tiles(world, pos),
        };
        serde_json::to_string(&frame).unwrap()
    }
}

impl Dungeon {
    fn build(map: &str, configure: impl FnOnce(&mut App)) -> Result<Self, JsError> {
        let text = bundled_map(map).ok_or_else(|| JsError::new("Unknown map"))?;
        let mut timer = TokenTimer::default();
        timer.0.pause();
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<ButtonInput<KeyCode>>()
            .insert_resource(MapText(text))
            .insert_resource(FrameSize(IVec2::splat(SIDE)))
            .insert_resource(Services::inline())
            .insert_resource(timer)
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                100,
            )))
            .add_plugins(GamePlugin);
        configure(&mut app);
        app.update();
        let world = app.world_mut();
        let player = world
            .query_filtered::<Entity, With<Player>>()
            .single(world)
            .map_err(|_| JsError::new("Map needs a player"))?;
        let game = Self {
            app,
            player,
            hit: false,
            defeated: false,
        };
        Ok(game)
    }

    fn command(&mut self, target: IVec2) {
        *self
            .app
            .world_mut()
            .get_mut::<MoveCommand>(self.player)
            .unwrap() = MoveCommand {
            target,
            relative: true,
            active: true,
            repeat: false,
            at_once: true,
        };
        self.hit = false;
        self.defeated = false;
    }

    fn ready(&mut self) -> bool {
        let world = self.app.world_mut();
        self.hit |= world
            .resource::<Messages<Hit>>()
            .iter_current_update_messages()
            .any(|hit| hit.source == self.player);
        self.defeated |= world
            .resource::<Messages<Died>>()
            .iter_current_update_messages()
            .any(|died| died.0 == self.player);
        // An exit or defeat queues a load for the *next* PreUpdate.
        world
            .resource::<Messages<LoadMap>>()
            .iter_current_update_messages()
            .next()
            .is_none()
            && !world.resource::<TurnState>().simulation
            && !world.contains_resource::<Cutscene>()
            && world.get::<Tokens>(self.player).unwrap().count > 0
            && world
                .query_filtered::<&Tokens, With<Enemy>>()
                .iter(world)
                .all(|t| t.count == 0)
    }

    // Resolve multi-pass movement, AI decisions, debts and map transitions.
    // Never run a frame pump between inputs, or spin forever on a bad map.
    fn settle(&mut self) -> Result<(), JsError> {
        for _ in 0..64 {
            if self.ready() {
                return Ok(());
            }
            self.app.update();
        }
        Err(JsError::new("Turn did not settle"))
    }
}

#[derive(Serialize)]
struct Frame {
    map: &'static str,
    position: [i32; 2],
    facing: [i32; 2],
    marker: char,
    hp: i32,
    max_hp: i32,
    hit: bool,
    defeated: bool,
    keys: usize,
    tiles: Vec<TileView>,
}

#[derive(Serialize)]
struct TileView {
    x: i32,
    y: i32,
    glyph: char,
    color: String,
    strike: bool,
}

fn tiles(world: &World, player: IVec2) -> Vec<TileView> {
    let frame = world.resource::<RenderBuffers>();
    let marks = &world.resource::<CellMarks>().0;
    let rules = world.resource::<Rules>();
    let mut cells = frame.current.clone();
    for object in &frame.objects {
        let cell = &mut cells[frame.idx(object.pos).unwrap()];
        // The camera stays north-up, but a view through a portal can turn.
        let turns = i32::from(object.quarters);
        if turns != 0 {
            cell.ch = rules
                .wall
                .turned(cell.ch, turns)
                .or_else(|| rules.v.turned(cell.ch, turns))
                .or_else(|| rules.triangle.turned(cell.ch, turns))
                .unwrap_or(cell.ch);
        }
        // Keep the game's own accent colours readable against real scenery.
        // Scenery, portals, remembered cells and fog retain their lighting.
        let entity = world.entity(object.entity);
        if entity.contains::<Player>()
            || entity.contains::<Enemy>()
            || entity.contains::<Item>()
            || entity.contains::<Exit>()
            || entity.contains::<PressurePlate>()
        {
            cell.color = entity.get::<Glyph>().unwrap().color;
        }
    }

    let mut tiles = Vec::new();
    for (i, mut cell) in cells.into_iter().enumerate() {
        if matches!(cell.ch, ' ' | '\0') {
            continue;
        }
        // No idle frames to grow the strike animation. Show the final mark
        // immediately, including on occupied cells and through portals.
        let mark = frame.seen[i].and_then(|s| marks.iter().find(|(p, _)| *p == s.world));
        if let Some((_, mark)) = mark {
            if matches!(cell.ch, '.' | '░') {
                cell = mark.ground;
            } else {
                cell.color = mark.tint;
            }
        }
        // Lift low luminance on the additive display, keeping the light
        // gradient and the contrast between visible and remembered cells.
        if frame.seen[i].is_some() {
            let lift = 150u8.saturating_sub(cell.color.grey().r);
            cell.color = cell.color.lerp(WHITE, lift / 2);
        }
        let offset = frame.pos_of(i) - player;
        tiles.push(TileView {
            x: offset.x,
            y: offset.y,
            glyph: cell.ch,
            color: cell.color.hex(),
            strike: mark.is_some(),
        });
    }
    tiles
}
