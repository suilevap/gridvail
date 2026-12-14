//! A turn-driven WebAssembly host. The game owns simulation and visibility.
//! The page only gets the small square of composed cells around the player.
#![cfg(target_family = "wasm")]

use std::time::Duration;

use bevy::{prelude::*, time::TimeUpdateStrategy};
use pav_ecs_game_bevy_port::{
    app::{bundled_map, CurrentMap, GamePlugin, LoadMap, MapText, BUNDLED_MAPS},
    content::map::{parse_map, SpawnKind},
    model::*,
    schedule::StartupPhase,
    service::Services,
};
use serde::Serialize;
use wasm_bindgen::prelude::*;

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

// Draw facing on the player, freeing the adjacent cell for keys and exits.
fn hide_marker(mut commands: Commands, markers: Query<Entity, With<BoundTo>>) {
    for marker in &markers {
        commands.entity(marker).remove::<Glyph>();
    }
}

#[wasm_bindgen]
impl Dungeon {
    #[wasm_bindgen(constructor)]
    pub fn new(map: &str) -> Result<Dungeon, JsError> {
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
            .add_plugins(GamePlugin)
            .add_systems(Startup, hide_marker.after(StartupPhase::Content));
        app.update();
        let world = app.world_mut();
        let player = world
            .query_filtered::<Entity, With<Player>>()
            .single(world)
            .map_err(|_| JsError::new("Map needs a player"))?;
        let mut game = Self {
            app,
            player,
            hit: false,
            defeated: false,
        };
        game.settle()?;
        Ok(game)
    }

    /// One cardinal step, or (0, 0) to spend a turn waiting. Like the agent
    /// API, commit a move immediately, even for attacks normally aimed on hold.
    pub fn step(&mut self, dx: i32, dy: i32) -> Result<(), JsError> {
        if dx.unsigned_abs().saturating_add(dy.unsigned_abs()) > 1 {
            return Err(JsError::new("Invalid direction"));
        }
        *self
            .app
            .world_mut()
            .get_mut::<MoveCommand>(self.player)
            .unwrap() = MoveCommand {
            target: IVec2::new(dx, dy),
            relative: true,
            active: true,
            repeat: false,
            at_once: true,
        };
        self.hit = false;
        self.defeated = false;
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
        let frame = Frame {
            map,
            position: pos.to_array(),
            facing: player.get::<Facing>().unwrap().0.to_array(),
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
    // Resolve multi-pass movement, AI decisions, debts and map transitions.
    // Never run a frame pump between inputs, or spin forever on a bad map.
    fn settle(&mut self) -> Result<(), JsError> {
        for _ in 0..64 {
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
            if world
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
            {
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
    visible: bool,
    strike: bool,
}

fn tiles(world: &World, player: IVec2) -> Vec<TileView> {
    let frame = world.resource::<RenderBuffers>();
    let marks = &world.resource::<CellMarks>().0;
    // Classify the winning objects before converting to pixel art. A wall,
    // a rail and an enemy may otherwise have the same directional glyph.
    let mut glyphs = vec![' '; frame.current.len()];
    for object in &frame.objects {
        let entity = world.entity(object.entity);
        let glyph = if entity.contains::<Portal>() {
            '░'
        } else if entity.contains::<Wall>() {
            '#'
        } else if entity.contains::<Rail>() {
            '='
        } else if entity.contains::<Enemy>() && object.cell.ch != '!' {
            'e'
        } else {
            object.cell.ch
        };
        glyphs[frame.idx(object.pos).unwrap()] = glyph;
    }
    let mut tiles = Vec::new();
    for (i, mut glyph) in glyphs.into_iter().enumerate() {
        let seen = frame.seen[i];
        if glyph == ' ' {
            glyph = match frame.current[i].ch {
                '░' => '░',
                '.' => '.',
                _ if seen.is_some() => '.',
                _ => continue,
            };
        }
        let offset = frame.pos_of(i) - player;
        tiles.push(TileView {
            x: offset.x,
            y: offset.y,
            glyph,
            visible: seen.is_some(),
            strike: seen.is_some_and(|s| marks.iter().any(|(cell, _)| *cell == s.world)),
        });
    }
    tiles
}
