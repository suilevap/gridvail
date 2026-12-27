use bevy::prelude::*;

use super::DynamicLight;
use crate::foundation::portal::CellTransform;
use crate::lighting::{self, dimmed, light_color, DARK_MAGENTA, MAGENTA};
use crate::model::*;

/// Colour of a portal's threshold and of portal walls seen from behind or
/// side-on; remembered ones are dimmer.
pub const PORTAL_COLOR: Rgb = MAGENTA;
pub const REMEMBERED_PORTAL_COLOR: Rgb = DARK_MAGENTA;
/// What an empty threshold shows instead of the floor's dot.
pub const PORTAL_GLYPH: char = '░';

/// Composes the frame the player sees.
///
/// The frame is a window of its own size onto the map (`RenderBuffers`),
/// recentred on the player when it follows them. Frame cells the player
/// sees (`PlayerView`) show the map cell they look onto, which behind a
/// portal is somewhere else on the map, even past its edge; objects there
/// are drawn once per frame cell showing their cell. Frame cells not seen
/// now show the map as remembered at their own position, in dimmer colours.
///
/// Portals show in `PORTAL_COLOR`: the threshold (the floor where the view
/// passes through a portal face, drawn as `PORTAL_GLYPH` when empty) and a
/// portal's wall seen from behind or side-on, so a portal stands out from
/// any side.
///
/// `CellMarks` tint whatever stands on the seen cells they mark, or replace
/// their floor where nothing does, in their own colours.
///
/// Two indexes are kept apart: map data (visibility, light) is indexed by
/// `MapGrid::idx`, frame data by `RenderBuffers::idx`.
#[allow(clippy::type_complexity)]
pub fn compose_frame(
    grid: Res<MapGrid>,
    dynamic: Res<DynamicLight>,
    // What is in sight beyond what the player sees (all, or an oval), and
    // what is marked on the floor.
    (reveal, area, marks, ages): (
        Option<Res<RevealAll>>,
        Option<Res<RevealArea>>,
        Option<Res<CellMarks>>,
        Option<Res<MarkAges>>,
    ),
    viewers: Query<(&Pos, &VisibilityMap, Option<&PlayerView>), With<Player>>,
    glyphs: Query<(
        Entity,
        &Pos,
        &Glyph,
        Option<&Speed>,
        Option<&AnimatedPos>,
        Has<BoundTo>,
    )>,
    children: Query<(Entity, &Pos, &Glyph, Option<&AnimatedPos>, &BoundTo)>,
    mut buffers: ResMut<RenderBuffers>,
) {
    let Ok((player, visibility, view)) = viewers.single() else {
        return;
    };
    // An area that hides the player's sight hides what they remember too.
    let remembers = !area.as_deref().is_some_and(|area| area.hides_sight);
    let known = |p: IVec2| {
        remembers
            && grid
                .idx(p)
                .and_then(|i| visibility.data.get(i))
                .is_some_and(|v| v.contains(Vis::KNOWN))
    };
    if buffers.follows_player {
        buffers.centre_on(player.0);
    }
    buffers.swap();
    buffers.current.fill(RenderCell::default());
    buffers.objects.clear();
    mark_seen(
        &mut buffers,
        &grid,
        visibility,
        view,
        reveal.is_some(),
        area.as_deref(),
    );

    for (entity, pos, glyph, speed, shown, bound) in glyphs.iter() {
        let Some(world) = grid.idx(pos.0) else {
            continue;
        };
        if bound {
            continue;
        }
        let drawn = RenderCell {
            ch: glyph.ch,
            color: glyph.color,
            depth: glyph.depth,
        };
        let shown = shown.copied().unwrap_or(AnimatedPos::at(pos.0));
        let mut instance = 0;
        let mut frame = buffers.seen_first[world];
        while frame != RenderBuffers::NO_CELL {
            let index = frame as usize;
            let seen = buffers.seen[index].expect("listed frame cells are seen");
            // Frame cells map to the map cells they show, so the object is
            // shown at the inverse of its own position.
            let inverse = seen.transform.inverse();
            draw(
                &mut buffers,
                index,
                entity,
                instance,
                inverse.apply_point(shown.drawn()),
                shown.lift,
                shown.height,
                inverse.quarters,
                drawn,
            );
            instance += 1;
            frame = buffers.seen_next[index];
        }
        // Static objects stay where they were last seen, where the frame
        // shows their own cell as remembered.
        if instance == 0 && speed.is_none() && known(pos.0) {
            if let Some(index) = buffers.idx(pos.0) {
                if buffers.seen[index].is_none() {
                    draw(
                        &mut buffers,
                        index,
                        entity,
                        0,
                        shown.drawn(),
                        shown.lift,
                        shown.height,
                        0,
                        drawn,
                    );
                }
            }
        }
    }

    // Children (such as the player's direction marker) go with each place
    // their parent is drawn, through the same transform: a marker in front
    // of the player stays there even when that is a portal's wall.
    for (entity, pos, glyph, shown, bound) in children.iter() {
        let drawn = RenderCell {
            ch: glyph.ch,
            color: glyph.color,
            depth: glyph.depth,
        };
        let shown = shown.copied().unwrap_or(AnimatedPos::at(pos.0));
        for i in 0..buffers.objects.len() {
            let parent = buffers.objects[i];
            if parent.entity != bound.parent {
                continue;
            }
            let inverse = buffers
                .idx(parent.pos)
                .and_then(|index| buffers.seen[index])
                .map_or(CellTransform::IDENTITY, |seen| seen.transform)
                .inverse();
            let Some(index) = buffers.idx(inverse.apply(pos.0)) else {
                continue;
            };
            let position = inverse.apply_point(shown.drawn());
            draw(
                &mut buffers,
                index,
                entity,
                parent.instance,
                position,
                shown.lift,
                shown.height,
                inverse.quarters,
                drawn,
            );
        }
    }

    let light_at = |p: IVec2| {
        // While the opening layout replaces the player's sight, light its
        // letters evenly, independent of lamps scattered across the map.
        if !remembers {
            return LightCell::of(LightKind::None, 28);
        }
        grid.idx(p)
            .and_then(|i| dynamic.data.get(i))
            .copied()
            .unwrap_or_default()
    };
    for index in 0..buffers.current.len() {
        let position = buffers.pos_of(index);
        let occupied = !matches!(buffers.current[index].ch, ' ' | '\0');
        let seen = buffers.seen[index];
        buffers.light[index] = match seen {
            Some(seen) => light_color(&light_at(seen.world)),
            None if known(position) => dimmed(light_color(&light_at(position))),
            None => Rgb::BLACK,
        };
        if seen.is_some() || known(position) {
            let cell = &mut buffers.current[index];
            light_cell(cell, seen, position, &grid, &light_at);
        } else if borders_known_background(&buffers, &known, position) {
            buffers.current[index] = RenderCell {
                ch: '?',
                color: Rgb::new(121, 63, 62),
                depth: 0,
            };
        }
        // Objects draw themselves; the ground under them stays blank.
        buffers.ground[index] = if occupied {
            RenderCell::default()
        } else {
            buffers.current[index]
        };
    }

    // Keep only objects that won their cell, and give them its lit color.
    // One partly sunk into the floor (rising or sinking) does not hide it.
    let buffers = &mut *buffers;
    let mut objects = std::mem::take(&mut buffers.objects);
    objects.retain_mut(|object| {
        let Some(index) = buffers.idx(object.pos) else {
            return false;
        };
        let cell = buffers.current[index];
        let shown = cell.ch == object.cell.ch && cell.depth == object.cell.depth;
        object.cell.color = cell.color;
        if shown && object.height < 1.0 {
            let mut floor = RenderCell::default();
            let position = buffers.pos_of(index);
            light_cell(&mut floor, buffers.seen[index], position, &grid, &light_at);
            buffers.ground[index] = floor;
        }
        shown
    });
    buffers.objects = objects;

    for &(cell, mark) in marks.iter().flat_map(|marks| &marks.0) {
        let Some(world) = grid.idx(cell) else {
            continue;
        };
        // Planted: nothing before its delay, then growing in.
        let grown = ages
            .as_ref()
            .and_then(|ages| ages.0.get(&cell))
            .map_or(f32::INFINITY, |age| (age - mark.delay) / MARK_GROWTH_SECS);
        if grown < 0.0 {
            continue;
        }
        let ground = match MARK_GROWTH.get(grown as usize) {
            Some(&ch) => RenderCell { ch, ..mark.ground },
            None => mark.ground,
        };
        let mut frame = buffers.seen_first[world];
        while frame != RenderBuffers::NO_CELL {
            let index = frame as usize;
            let at = buffers.pos_of(index);
            let mut stood_on = false;
            for object in buffers.objects.iter_mut().filter(|object| object.pos == at) {
                object.cell.color = mark.tint;
                stood_on = true;
            }
            if !stood_on {
                buffers.ground[index] = ground;
            }
            frame = buffers.seen_next[index];
        }
    }
}

/// How a slam a mark foresees is drawn, on what would be slammed into.
pub const SLAM_GLYPH: char = '╳';

/// Adds what the marks in sight foresee to the frame's effects, above
/// everything, once each mark has been planted, in its colour: an arrow
/// where a body it sends would end up, pointing the way it would come, and
/// `SLAM_GLYPH` on what it would slam into. Through a portal, where the
/// player sees those cells, turned with it.
pub fn compose_mark_arrows(
    grid: Res<MapGrid>,
    (marks, ages): (Option<Res<CellMarks>>, Option<Res<MarkAges>>),
    mut buffers: ResMut<RenderBuffers>,
) {
    for &(cell, mark) in marks.iter().flat_map(|marks| &marks.0) {
        let Some(sent) = mark.sent else {
            continue;
        };
        let planted = ages
            .as_ref()
            .and_then(|ages| ages.0.get(&cell))
            .is_some_and(|age| *age >= mark.delay);
        if !planted {
            continue;
        }
        let end = cell + sent.to;
        let arrow = (sent.to != IVec2::ZERO).then_some((end, Some(sent.way)));
        let slam = sent.slams.then_some((end + sent.way, None));
        for (at, way) in arrow.into_iter().chain(slam) {
            let at = grid.safe_pos(at);
            let Some(world) = grid.idx(at) else {
                continue;
            };
            let mut frame = buffers.seen_first[world];
            while frame != RenderBuffers::NO_CELL {
                let index = frame as usize;
                if let Some(seen) = buffers.seen[index] {
                    let inverse = seen.transform.inverse();
                    buffers.effects.push(EffectCell {
                        position: inverse.apply_point(at.as_vec2()),
                        ch: SLAM_GLYPH,
                        arrow: way.map(|way| inverse.turn_vec(way.as_vec2())),
                        color: mark.tint,
                        alpha: 1.0,
                        ..default()
                    });
                }
                frame = buffers.seen_next[index];
            }
        }
    }
}

/// Lights frame cell `cell` at `position`, seen now through `seen` or else
/// remembered: an empty one becomes floor (or a portal's threshold), and an
/// object's glyph takes the local light, retaining its identifying tint.
fn light_cell(
    cell: &mut RenderCell,
    seen: Option<SeenCell>,
    position: IVec2,
    grid: &MapGrid,
    light_at: &impl Fn(IVec2) -> LightCell,
) {
    let occupied = !matches!(cell.ch, ' ' | '\0');
    if let Some(seen) = seen {
        shade(cell, true, light_color(&light_at(seen.world)));
        // The threshold's floor, or the portal's own wall when the view
        // does not pass through it.
        if seen.portal && !occupied {
            *cell = RenderCell {
                ch: PORTAL_GLYPH,
                color: PORTAL_COLOR,
                depth: 0,
            };
        } else if occupied && grid.portal_at(seen.world).is_some() {
            cell.color = PORTAL_COLOR;
        }
    } else {
        let light = light_at(position);
        shade(cell, is_hex_pos(position), light_color(&light));
        cell.color = dimmed(cell.color);
        if occupied && grid.portal_at(position).is_some() {
            cell.color = REMEMBERED_PORTAL_COLOR;
        }
    }
}

/// Fills `seen` and the lists of frame cells showing each map cell, from
/// the player's view through portals. Without one (tests that build only a
/// visibility map), visible cells are seen directly. With `reveal`, every
/// other cell is seen directly too; with `area`, every other cell within it
/// (and only those, if it hides the player's sight).
fn mark_seen(
    buffers: &mut RenderBuffers,
    grid: &MapGrid,
    visibility: &VisibilityMap,
    view: Option<&PlayerView>,
    reveal: bool,
    area: Option<&RevealArea>,
) {
    let map_cells = (grid.width * grid.height) as usize;
    if buffers.seen_first.len() != map_cells {
        buffers.seen_first.resize(map_cells, RenderBuffers::NO_CELL);
    }
    buffers.seen.fill(None);
    buffers.seen_first.fill(RenderBuffers::NO_CELL);
    let mark = |buffers: &mut RenderBuffers, frame: IVec2, seen: SeenCell| {
        let (Some(index), Some(world)) = (buffers.idx(frame), grid.idx(seen.world)) else {
            return;
        };
        buffers.seen[index] = Some(seen);
        buffers.seen_next[index] = buffers.seen_first[world];
        buffers.seen_first[world] = index as u32;
    };
    let directly = |p: IVec2| SeenCell {
        world: p,
        transform: CellTransform::IDENTITY,
        portal: false,
    };
    let sight = !area.is_some_and(|area| area.hides_sight);
    match view {
        _ if !sight => {}
        Some(view) => {
            for sample in &view.samples {
                if sample.value > VISIBILITY_THRESHOLD {
                    let seen = SeenCell {
                        world: sample.world,
                        transform: sample.transform,
                        portal: sample.portal,
                    };
                    mark(buffers, view.pos + sample.delta, seen);
                }
            }
        }
        None => {
            for index in 0..buffers.seen.len() {
                let p = buffers.pos_of(index);
                let visible = grid
                    .idx(p)
                    .and_then(|i| visibility.data.get(i))
                    .is_some_and(|v| v.contains(Vis::VISIBLE));
                if visible {
                    mark(buffers, p, directly(p));
                }
            }
        }
    }
    if reveal || area.is_some() {
        for index in 0..buffers.seen.len() {
            let p = buffers.pos_of(index);
            if buffers.seen[index].is_none() && (reveal || area.is_some_and(|a| a.contains(p))) {
                mark(buffers, p, directly(p));
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw(
    buffers: &mut RenderBuffers,
    index: usize,
    entity: Entity,
    instance: u16,
    position: Vec2,
    lift: f32,
    height: f32,
    quarters: u8,
    drawn: RenderCell,
) {
    if buffers.current[index].depth <= drawn.depth {
        buffers.current[index] = drawn;
    }
    let pos = buffers.pos_of(index);
    buffers.objects.push(ObjectCell {
        entity,
        instance,
        pos,
        position,
        lift,
        height,
        quarters,
        cell: drawn,
    });
}

fn shade(cell: &mut RenderCell, floor: bool, color: Rgb) {
    if cell.ch == ' ' || cell.ch == '\0' {
        if floor {
            cell.ch = '.';
            // Subdued stipple leaves the actors and wall outlines legible.
            cell.color = Rgb::BLACK.lerp(color, 115);
        }
    } else {
        // Retain the information in the glyph's own colour (enemy mood,
        // items and exits). Portal and combat overlays still take priority.
        cell.color = match cell.color {
            lighting::GRAY => color,
            lighting::DARK_GRAY => dimmed(color),
            lighting::WHITE if cell.ch == '@' => Rgb::new(255, 248, 222),
            lighting::WHITE => color,
            lighting::YELLOW => color.lerp(Rgb::new(255, 195, 65), 220),
            lighting::DARK_RED => color.lerp(Rgb::new(222, 72, 62), 200),
            tint => color.lerp(tint, 210),
        };
    }
}

/// Whether an unknown cell borders a known, empty one (drawn as `?`). A
/// frame cell seen now counts as known.
fn borders_known_background(
    buffers: &RenderBuffers,
    known: &impl Fn(IVec2) -> bool,
    at: IVec2,
) -> bool {
    [IVec2::NEG_Y, IVec2::NEG_X, IVec2::X, IVec2::Y]
        .into_iter()
        .any(|delta| {
            let neighbour = at + delta;
            let Some(index) = buffers.idx(neighbour) else {
                return false;
            };
            (buffers.seen[index].is_some() || known(neighbour)) && buffers.current[index].depth == 0
        })
}

/// Lists the particles in sight, at their place in the frame (through a
/// portal, where the player sees them through it, turned with it). None
/// off the map: sight never shows past its edge.
pub fn compose_effects(
    grid: Res<MapGrid>,
    particles: Query<&Particle>,
    mut buffers: ResMut<RenderBuffers>,
) {
    buffers.effects.clear();
    for particle in particles.iter().filter(|particle| particle.appeared()) {
        let cell = particle.position.round().as_ivec2();
        let Some(world) = grid.idx(cell) else {
            continue;
        };
        let mut frame = buffers.seen_first[world];
        while frame != RenderBuffers::NO_CELL {
            let index = frame as usize;
            if let Some(seen) = buffers.seen[index] {
                let inverse = seen.transform.inverse();
                buffers.effects.push(EffectCell {
                    position: inverse.apply_point(particle.position),
                    ch: particle.ch,
                    stroke: particle.stroke.map(|way| inverse.turn_vec(way)),
                    color: particle.shown_color(),
                    alpha: particle.alpha(),
                    ..default()
                });
            }
            frame = buffers.seen_next[index];
        }
    }
}
