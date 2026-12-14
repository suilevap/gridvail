//! The same motion, light and particle systems as the regular game, without
//! a windowing backend, text layout, render graph or GPU pipeline startup.
use super::*;
use pav_ecs_game_bevy_port::{
    animation::ObjectAnimationPlugin,
    app::{Intro, IntroLayout},
    camera::CameraOperator,
    effects::EffectsPlugin,
    presentation::glow::AirBaker,
};

#[wasm_bindgen]
pub struct Scene {
    game: Dungeon,
    ready: bool,
    locked: bool,
    glow: AirBaker,
    light: Vec<u8>,
    rotation: f32,
    dirty: bool,
}

fn zoom(wide: bool) -> f32 {
    if wide {
        1.0
    } else {
        2.0
    }
}

#[wasm_bindgen]
impl Scene {
    #[wasm_bindgen(constructor)]
    pub fn new(map: &str, wide: bool, intro: bool) -> Result<Scene, JsError> {
        let game = Dungeon::build(map, |app| {
            app.add_plugins((ObjectAnimationPlugin, EffectsPlugin));
            if intro {
                // The title can be centred far from the player's spawn.
                app.insert_resource(Intro(IntroLayout::Title))
                    .insert_resource(FrameSize(IVec2::new(128, 80)));
            } else {
                app.insert_resource(FrameSize(IVec2::splat(48)));
            }
            let mut camera = app.world_mut().resource_mut::<CameraOperator>();
            camera.zoom_to(zoom(wide));
            camera.snap();
        })?;
        Ok(Self {
            game,
            ready: false,
            locked: false,
            glow: AirBaker::default(),
            light: Vec::new(),
            rotation: f32::NAN,
            dirty: false,
        })
    }

    pub fn input(&mut self, dx: i32, dy: i32) -> bool {
        if !self.ready || dx.unsigned_abs().saturating_add(dy.unsigned_abs()) > 1 {
            return false;
        }
        let world = self.game.app.world();
        let direction = world
            .resource::<ViewCamera>()
            .map_direction(IVec2::new(dx, dy));
        let pos = world.get::<Pos>(self.game.player).unwrap().0;
        self.locked = world
            .resource::<MapGrid>()
            .get(pos + direction)
            .and_then(|e| world.get::<Door>(e))
            .is_some_and(|door| !door.open);
        self.game.command(direction);
        self.ready = false;
        true
    }

    /// Advance by elapsed page time. Resolve pure simulation passes before
    /// drawing, so collisions and AI don't cost an extra display frame each.
    /// Bit 0 says a gesture can be accepted, bit 1 keeps the frame loop awake.
    pub fn advance(&mut self, ms: f32, wide: bool) -> u8 {
        let world = self.game.app.world_mut();
        if !world.contains_resource::<Cutscene>() {
            // Only cover the field that the glasses can show, plus room for
            // camera motion and the bloom kernel.
            let far = wide || world.resource::<ViewCamera>().zoom < 1.9;
            world.resource_mut::<FrameSize>().0 = IVec2::splat(if far { 48 } else { 32 });
            let mut camera = world.resource_mut::<CameraOperator>();
            if camera.target_zoom() != zoom(wide) {
                camera.zoom_to(zoom(wide));
            }
        }
        let mut delta = Duration::from_secs_f32(ms.clamp(0.0, 250.0) / 1000.0);
        for _ in 0..6 {
            *self
                .game
                .app
                .world_mut()
                .resource_mut::<TimeUpdateStrategy>() = TimeUpdateStrategy::ManualDuration(delta);
            self.game.app.update();
            self.ready = self.game.ready();
            if !self.game.app.world().resource::<TurnState>().simulation {
                break;
            }
            delta = Duration::ZERO;
        }
        let world = self.game.app.world_mut();
        let active = !self.ready
            || world
                .resource::<TurnPacing>()
                .animation()
                .is_some_and(|t| !t.is_zero())
            || world
                .query_filtered::<(), With<Particle>>()
                .iter(world)
                .next()
                .is_some()
            || (world.resource::<ViewCamera>().zoom - zoom(wide)).abs() > 0.001;
        u8::from(self.ready) | (u8::from(active) << 1)
    }

    /// Small, infrequent HUD update. No scene serialization on this path.
    pub fn status(&self) -> String {
        let world = self.game.app.world();
        let player = world.entity(self.game.player);
        let text = world.resource::<CurrentMap>().text;
        let map = BUNDLED_MAPS.iter().find(|(_, t)| *t == text).unwrap().0;
        let pos = player.get::<Pos>().unwrap().0;
        let hp = player.get::<Health>().unwrap();
        let keys = player
            .get::<Inventory>()
            .unwrap()
            .0
            .iter()
            .filter(|&&e| world.get::<Key>(e).is_some())
            .count();
        serde_json::json!({
            "map":map, "position":pos.to_array(), "hp":hp.hp, "max_hp":hp.max,
            "keys":keys, "hit":self.game.hit, "defeated":self.game.defeated,
            "locked":self.locked,
            "danger":world.resource::<CellMarks>().0.iter().any(|(p,_)| *p==pos),
            "alert":world.resource::<RenderBuffers>().objects.iter().any(|o| o.cell.ch=='!'),
        })
        .to_string()
    }

    /// Packed view header followed by x, y, Unicode, RGB and opacity per
    /// visible sprite. All coordinates are in view cells about screen centre.
    pub fn sprites(&mut self) -> Vec<f32> {
        let world = self.game.app.world();
        let camera = world.resource::<ViewCamera>();
        let frame = world.resource::<RenderBuffers>();
        let rules = world.resource::<Rules>();
        let origin = camera.to_view(frame.origin.as_vec2() - Vec2::splat(0.5));
        let mut out = Vec::with_capacity(2048);
        out.extend([
            camera.zoom,
            -camera.quarter_remainder(),
            -camera.rotation,
            origin.x,
            origin.y,
            frame.width as f32,
            frame.height as f32,
        ]);
        let mut push = |at: Vec2, ch: char, color: Rgb, alpha: f32| {
            if alpha > 0.0 && at.x.abs() < 20.0 && at.y.abs() < 18.0 {
                let rgb = u32::from_be_bytes([0, color.r, color.g, color.b]);
                out.extend([at.x, at.y, ch as u32 as f32, rgb as f32, alpha]);
            }
        };
        for (i, cell) in frame.ground.iter().enumerate() {
            if !matches!(cell.ch, ' ' | '\0') {
                push(
                    camera.to_view(frame.pos_of(i).as_vec2()),
                    cell.ch,
                    cell.color,
                    1.0,
                );
            }
        }
        let mut objects: Vec<_> = frame.objects.iter().collect();
        objects.sort_by_key(|o| o.cell.depth);
        for object in objects {
            let turns = camera.quarter_turns() + i32::from(object.quarters);
            let mut ch = object.cell.ch;
            if turns % 4 != 0 {
                ch = rules
                    .wall
                    .turned(ch, turns)
                    .or_else(|| rules.triangle.turned(ch, turns))
                    .or_else(|| rules.v.turned(ch, turns))
                    .unwrap_or(ch);
            }
            let at = camera.to_view(object.position) - Vec2::Y * object.lift * camera.zoom;
            push(at, ch, object.cell.color, object.height);
        }
        let quarter = Rot2::radians(-(camera.quarter_turns() as f32) * std::f32::consts::FRAC_PI_2);
        for effect in &frame.effects {
            let ch = match (effect.arrow, effect.stroke) {
                (Some(way), _) => arrow_glyph(quarter * way),
                (None, Some(way)) => stroke_glyph(quarter * way),
                _ => effect.ch,
            };
            push(
                camera.to_view(effect.position),
                ch,
                effect.color,
                effect.alpha,
            );
        }

        // Reuse the game's bloom and haze bake. Only upload the one-pixel-
        // per-cell texture when its lighting changes.
        let count = frame.light.len();
        let mut changed = self.light.len() != count * 4 || self.rotation != camera.rotation;
        if self.light.len() != count * 4 {
            self.glow.resize(count);
            self.light.resize(count * 4, 0);
        }
        for (index, color) in frame.light.iter().enumerate() {
            let p = frame.pos_of(index) - frame.origin;
            let i = ((p.y * frame.width + p.x) * 4) as usize;
            let rgba = [
                color.r,
                color.g,
                color.b,
                if frame.seen[index].is_some() { 255 } else { 0 },
            ];
            changed |= self.light[i..i + 4] != rgba;
            self.light[i..i + 4].copy_from_slice(&rgba);
        }
        if changed {
            self.rotation = camera.rotation;
            self.glow.bake(
                &self.light,
                IVec2::new(frame.width, frame.height),
                camera.turn().inverse() * Vec2::NEG_Y * 2.0,
            );
            self.dirty = true;
        }
        out
    }

    pub fn glow(&mut self) -> Option<Vec<u8>> {
        std::mem::take(&mut self.dirty).then(|| self.glow.air.clone())
    }
}
