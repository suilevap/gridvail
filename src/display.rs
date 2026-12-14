//! Meta Ray-Ban Display host for the regular WebGL game. The page supplies
//! discrete gestures and a compact HUD. Bevy owns all simulation and drawing.
use std::{cell::OnceCell, time::Duration};

use bevy::{
    prelude::*,
    winit::{EventLoopProxy, EventLoopProxyWrapper, UpdateMode, WinitSettings, WinitUserEvent},
};
use pav_ecs_game_bevy_port::{
    app::{CurrentMap, LoadMap, BUNDLED_MAPS},
    camera::CameraOperator,
    content::map::{parse_map, SpawnKind},
    model::*,
    rendering::ExternalHud,
    schedule::PlayerCommands,
    simulation::player_input,
};
use serde_json::json;
use wasm_bindgen::prelude::*;

#[wasm_bindgen(module = "/web/display.mjs")]
extern "C" {
    fn has_display_host() -> bool;
    fn display_started(maps: String);
    fn display_input() -> u8;
    fn display_wide() -> bool;
    fn display_paused() -> bool;
    fn display_status(state: String);
}

// A gesture can arrive between frames, while Winit is asleep.
thread_local! {
    static PROXY: OnceCell<EventLoopProxy<WinitUserEvent>> = const { OnceCell::new() };
}

#[wasm_bindgen]
pub fn wake_display() {
    PROXY.with(|slot| {
        if let Some(proxy) = slot.get() {
            let _ = proxy.send_event(WinitUserEvent::WakeUp);
        }
    });
}

pub fn install_if_present(app: &mut App) {
    if !has_display_host() {
        return;
    }
    app.world_mut().resource_mut::<TokenTimer>().0.pause();
    // A long pause between swipes mustn't consume the first animation frame.
    app.world_mut()
        .resource_mut::<Time<Virtual>>()
        .set_max_delta(Duration::from_millis(50));
    app.insert_resource(ExternalHud)
        .init_resource::<DisplayTurn>()
        .add_systems(Startup, start)
        .add_systems(Update, accept.in_set(PlayerCommands).after(player_input))
        .add_systems(Last, (report, pace).chain());
}

fn zoom() -> f32 {
    if display_wide() {
        1.0
    } else {
        2.0
    }
}

fn start(proxy: Res<EventLoopProxyWrapper>, mut camera: ResMut<CameraOperator>) {
    PROXY.with(|slot| {
        let _ = slot.set((**proxy).clone());
    });
    camera.zoom_to(zoom());
    camera.snap();
    let maps: Vec<_> = BUNDLED_MAPS
        .iter()
        .filter(|(_, text)| {
            parse_map(text)
                .2
                .iter()
                .any(|c| c.kind == SpawnKind::Player)
        })
        .map(|(name, _)| *name)
        .collect();
    display_started(json!(maps).to_string());
}

// Collect outcomes across all passes of one move, including a possible map
// change or restart. Report only once the next turn can accept input.
#[derive(Resource, Default)]
struct DisplayTurn {
    ready: bool,
    hit: bool,
    defeated: bool,
    locked: bool,
}

fn accept(
    mut state: ResMut<DisplayTurn>,
    turn: Res<TurnState>,
    cutscene: Option<Res<Cutscene>>,
    camera: Res<ViewCamera>,
    grid: Res<MapGrid>,
    doors: Query<&Door>,
    mut player: Query<(&Pos, &Tokens, &mut MoveCommand), With<Player>>,
) {
    if !state.ready || cutscene.is_some() || turn.simulation || display_paused() {
        return;
    }
    let Ok((pos, tokens, mut command)) = player.single_mut() else {
        return;
    };
    if tokens.count <= 0 || command.active {
        return;
    }
    let screen = match display_input() {
        1 => IVec2::NEG_Y,
        2 => IVec2::X,
        3 => IVec2::Y,
        4 => IVec2::NEG_X,
        5 => IVec2::ZERO,
        _ => return,
    };
    let target = camera.map_direction(screen);
    *state = DisplayTurn {
        locked: grid
            .get(pos.0 + target)
            .is_some_and(|e| doors.get(e).is_ok_and(|door| !door.open)),
        ..default()
    };
    *command = MoveCommand {
        active: true,
        relative: true,
        at_once: true,
        target,
        ..default()
    };
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn report(
    mut state: ResMut<DisplayTurn>,
    mut hits: MessageReader<Hit>,
    mut deaths: MessageReader<Died>,
    mut loads: MessageReader<LoadMap>,
    turn: Res<TurnState>,
    cutscene: Option<Res<Cutscene>>,
    player: Query<(Entity, &Tokens, &Pos, &Health, &Inventory), With<Player>>,
    enemies: Query<&Tokens, With<Enemy>>,
    keys: Query<(), With<Key>>,
    current: Res<CurrentMap>,
    marks: Res<CellMarks>,
    buffers: Res<RenderBuffers>,
) {
    let Ok((entity, tokens, pos, hp, items)) = player.single() else {
        return;
    };
    for hit in hits.read() {
        state.hit |= hit.source == entity;
    }
    for death in deaths.read() {
        state.defeated |= death.0 == entity;
    }
    if loads.read().count() > 0
        || cutscene.is_some()
        || turn.simulation
        || tokens.count <= 0
        || enemies.iter().any(|t| t.count > 0)
        || state.ready
    {
        return;
    }
    state.ready = true;
    let map = BUNDLED_MAPS
        .iter()
        .find(|(_, text)| *text == current.text)
        .unwrap()
        .0;
    display_status(
        json!({
            "map": map, "position": pos.0.to_array(),
            "hp": hp.hp, "max_hp": hp.max,
            "keys": items.0.iter().filter(|&&e| keys.contains(e)).count(),
            "danger": marks.0.iter().any(|(cell, _)| *cell == pos.0),
            "alert": buffers.objects.iter().any(|o| o.cell.ch == '!'),
            "hit": state.hit, "defeated": state.defeated, "locked": state.locked,
        })
        .to_string(),
    );
}

// Run normally through the intro, multi-pass turns, camera motion, light
// fades and particle tails. A quiet board only needs to wake for input.
fn pace(
    mut settings: ResMut<WinitSettings>,
    state: Res<DisplayTurn>,
    cutscene: Option<Res<Cutscene>>,
    mut camera: ResMut<CameraOperator>,
    particles: Query<(), With<Particle>>,
    pacing: Res<TurnPacing>,
    time: Res<Time>,
    mut tail: Local<f32>,
) {
    let zoom = zoom();
    let changing_zoom = cutscene.is_none() && camera.target_zoom() != zoom;
    if changing_zoom {
        camera.zoom_to(zoom);
    }
    if changing_zoom
        || !state.ready
        || cutscene.is_some()
        || !particles.is_empty()
        || pacing.animation().is_some_and(|t| !t.is_zero())
    {
        *tail = 0.8;
    } else {
        *tail -= time.delta_secs();
    }
    let mode = if *tail > 0.0 && !display_paused() {
        UpdateMode::Continuous
    } else {
        UpdateMode::reactive_low_power(Duration::from_secs(60))
    };
    settings.focused_mode = mode;
    settings.unfocused_mode = mode;
}
