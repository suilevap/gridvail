use bevy::ecs::system::RunSystemOnce;
use bevy::prelude::*;

use super::*;
use crate::lighting::{GRAY, RED, WHITE, YELLOW};
use crate::model::*;
use crate::simulation::test_app;

fn visibility(cells: &[(IVec2, Vis)]) -> VisibilityMap {
    let mut data = vec![Vis::empty(); 64];
    for (pos, value) in cells {
        data[(pos.y * 8 + pos.x) as usize] = *value;
    }
    VisibilityMap { revision: 0, data }
}

#[test]
fn the_floor_shows_under_a_wall_rising_or_sinking() {
    let mut app = test_app::headless();
    app.insert_resource(DynamicLight::sized(64))
        .insert_resource(RenderBuffers::new(8, 8));
    let seen = Vis::VISIBLE | Vis::KNOWN;
    app.world_mut().spawn((
        Player(0),
        Pos(IVec2::ZERO),
        Speed::default(),
        visibility(&[
            (IVec2::new(0, 0), seen),
            (IVec2::new(1, 0), seen),
            (IVec2::new(2, 0), seen),
        ]),
    ));
    let standing = IVec2::new(1, 0);
    let sinking = IVec2::new(2, 0);
    app.world_mut()
        .spawn((Pos(standing), Glyph::new('#', 1, GRAY)));
    let wall = app
        .world_mut()
        .spawn((
            Pos(sinking),
            Glyph::new('#', 1, GRAY),
            AnimatedPos {
                height: 0.5,
                ..AnimatedPos::at(sinking)
            },
        ))
        .id();
    app.world_mut().run_system_once(compose_frame).unwrap();
    let buffers = app.world().resource::<RenderBuffers>();

    let ground = |p: IVec2| buffers.ground[buffers.idx(p).unwrap()].ch;
    assert_eq!(
        buffers.ground[buffers.idx(standing).unwrap()],
        RenderCell::default(),
        "a standing wall hides the floor"
    );
    assert_eq!(ground(sinking), '.', "a sinking one does not");
    let drawn = buffers
        .objects
        .iter()
        .find(|object| object.entity == wall)
        .expect("the sinking wall is still drawn");
    assert_eq!(drawn.height, 0.5);
}

#[test]
fn a_reveal_area_shows_only_the_cells_within_it() {
    let mut app = test_app::headless();
    app.insert_resource(DynamicLight::sized(64))
        .insert_resource(RenderBuffers::new(8, 8))
        .insert_resource(RevealArea {
            oval: crate::foundation::oval::Oval {
                centre: Vec2::new(5.0, 5.0),
                radii: Vec2::new(2.0, 1.0),
            },
            hides_sight: false,
        });
    app.world_mut().spawn((
        Player(0),
        Pos(IVec2::ZERO),
        Speed::default(),
        visibility(&[(IVec2::ZERO, Vis::VISIBLE | Vis::KNOWN)]),
    ));
    app.world_mut().run_system_once(compose_frame).unwrap();
    let buffers = app.world().resource::<RenderBuffers>();
    let seen = |p: IVec2| buffers.seen[buffers.idx(p).unwrap()].is_some();
    assert!(seen(IVec2::ZERO), "what the player sees");
    assert!(seen(IVec2::new(5, 5)) && seen(IVec2::new(7, 5)) && seen(IVec2::new(5, 4)));
    assert!(
        !seen(IVec2::new(5, 3)) && !seen(IVec2::new(7, 6)),
        "outside the oval"
    );
    assert!(!seen(IVec2::new(2, 2)));

    // Hiding the player's sight, only the oval is seen.
    app.world_mut().resource_mut::<RevealArea>().hides_sight = true;
    app.world_mut().run_system_once(compose_frame).unwrap();
    let buffers = app.world().resource::<RenderBuffers>();
    let seen = |p: IVec2| buffers.seen[buffers.idx(p).unwrap()].is_some();
    assert!(!seen(IVec2::ZERO), "not what the player sees");
    assert!(seen(IVec2::new(5, 5)));
    assert_eq!(
        buffers.current[buffers.idx(IVec2::ZERO).unwrap()],
        RenderCell::default(),
        "nor what they remember"
    );
}

#[test]
fn static_decor_renders_when_known_but_unseen() {
    let mut app = test_app::headless();
    app.insert_resource(DynamicLight::sized(64))
        .insert_resource(RenderBuffers::new(8, 8));
    app.world_mut().spawn((
        Player(0),
        Pos(IVec2::ZERO),
        Speed::default(),
        visibility(&[
            (IVec2::new(0, 0), Vis::VISIBLE | Vis::KNOWN),
            (IVec2::new(1, 0), Vis::KNOWN),
            (IVec2::new(2, 0), Vis::KNOWN),
        ]),
    ));
    app.world_mut()
        .spawn((Pos(IVec2::new(1, 0)), Glyph::new('#', 1, GRAY)));
    app.world_mut().spawn((
        Pos(IVec2::new(2, 0)),
        Speed::default(),
        Glyph::new('e', 1, RED),
    ));
    app.world_mut().run_system_once(compose_frame).unwrap();
    let frame = &app.world().resource::<RenderBuffers>().current;
    assert_eq!(
        (frame[0].ch, frame[1].ch, frame[2].ch, frame[3].ch),
        ('.', '#', '.', '?')
    );
}

#[test]
fn each_frame_cell_records_the_light_it_shows() {
    let mut app = test_app::headless();
    let mut light = DynamicLight::sized(64);
    light.data[0] = LightCell::of(LightKind::Fire, 200);
    light.data[1] = LightCell::of(LightKind::Fire, 200);
    light.data[2] = LightCell::of(LightKind::Fire, 200);
    app.insert_resource(light)
        .insert_resource(RenderBuffers::new(8, 8));
    app.world_mut().spawn((
        Player(0),
        Pos(IVec2::ZERO),
        Speed::default(),
        visibility(&[
            (IVec2::new(0, 0), Vis::VISIBLE | Vis::KNOWN),
            (IVec2::new(1, 0), Vis::KNOWN),
        ]),
    ));
    app.world_mut().run_system_once(compose_frame).unwrap();
    let buffers = app.world().resource::<RenderBuffers>();
    let lit = crate::lighting::light_color(&LightCell::of(LightKind::Fire, 200));
    let at = |x| buffers.light[buffers.idx(IVec2::new(x, 0)).unwrap()];
    assert_eq!(at(0), lit, "seen");
    assert_eq!(at(1), crate::lighting::dimmed(lit), "remembered");
    assert_eq!(at(2), Rgb::BLACK, "unknown, though lit");
}

#[test]
fn static_light_rebuilds_only_on_change() {
    let mut app = test_app::headless();
    app.insert_resource(StaticLight::new())
        .insert_resource(DynamicLight::sized(64));
    let lamp = app
        .world_mut()
        .spawn((
            Pos(IVec2::new(4, 4)),
            LightSource {
                radius: 2,
                kind: LightKind::Fire,
                value: 100,
            },
            FovResult {
                revision: 0,
                obstacle_revision: 0,
                portal_revision: 0,
                pos: IVec2::new(4, 4),
                radius: 2,
                data: vec![1.0; 64],
                samples: vec![crate::foundation::fov::ViewSample {
                    delta: IVec2::ZERO,
                    world: IVec2::new(4, 4),
                    transform: crate::foundation::portal::CellTransform::IDENTITY,
                    value: 1.0,
                    portal: false,
                }],
            },
        ))
        .id();
    app.world_mut()
        .run_system_once(render_light_layers)
        .unwrap();
    assert_eq!(
        app.world().resource::<DynamicLight>().data[36].level(LightKind::Fire),
        100
    );
    app.world_mut().get_mut::<FovResult>(lamp).unwrap().revision = 7;
    app.world_mut()
        .run_system_once(render_light_layers)
        .unwrap();
    assert_eq!(
        app.world().resource::<StaticLight>().last_seen_revisions,
        vec![(lamp, 7)]
    );
}

#[test]
fn a_key_keeps_its_colour_in_lantern_light_and_dims_in_memory() {
    let mut app = test_app::headless();
    let mut light = DynamicLight::sized(64);
    light.data.fill(LightCell::of(LightKind::None, 33));
    app.insert_resource(light)
        .insert_resource(RenderBuffers::new(8, 8));
    let seen = Vis::VISIBLE | Vis::KNOWN;
    app.world_mut().spawn((
        Player(0),
        Pos(IVec2::ZERO),
        visibility(&[
            (IVec2::ZERO, seen),
            (IVec2::X, seen),
            (IVec2::new(2, 0), Vis::KNOWN),
        ]),
    ));
    for x in [1, 2] {
        app.world_mut()
            .spawn((Pos(IVec2::new(x, 0)), Glyph::new('♀', 0, YELLOW)));
    }
    app.world_mut().run_system_once(compose_frame).unwrap();
    let buffers = app.world().resource::<RenderBuffers>();
    let key = buffers.current[1].color;
    assert!(key.r > key.g && key.g > key.b);
    assert_ne!(key, buffers.light[1]);
    assert!(
        key.r > buffers.current[0].color.r,
        "stands out from the floor"
    );
    assert_eq!(buffers.current[2].color, crate::lighting::dimmed(key));
}

#[test]
fn every_glyph_entity_is_an_object_above_the_ground() {
    let mut app = test_app::headless();
    app.insert_resource(DynamicLight::sized(64))
        .insert_resource(RenderBuffers::new(8, 8));
    let seen = Vis::VISIBLE | Vis::KNOWN;
    let player = app
        .world_mut()
        .spawn((
            Player(0),
            Pos(IVec2::ZERO),
            Speed::default(),
            Glyph::new('@', 1, WHITE),
            visibility(&[
                (IVec2::new(0, 0), seen),
                (IVec2::new(1, 0), seen),
                (IVec2::new(2, 0), seen),
            ]),
        ))
        .id();
    // A marker hidden behind a wall is not drawn; the wall is.
    app.world_mut()
        .spawn((Pos(IVec2::new(1, 0)), Glyph::new('i', 0, WHITE)));
    let wall = app
        .world_mut()
        .spawn((Pos(IVec2::new(1, 0)), Glyph::new('#', 1, GRAY)))
        .id();
    app.world_mut().run_system_once(compose_frame).unwrap();
    let buffers = app.world().resource::<RenderBuffers>();
    let flat: Vec<char> = buffers.current[..3].iter().map(|cell| cell.ch).collect();
    let ground: Vec<char> = buffers.ground[..3].iter().map(|cell| cell.ch).collect();
    assert_eq!(flat, ['@', '#', '.']);
    assert_eq!(
        ground,
        ['\0', '\0', '.'],
        "ground stays blank under objects"
    );
    let mut objects: Vec<Entity> = buffers.objects.iter().map(|o| o.entity).collect();
    objects.sort();
    let mut expected = vec![player, wall];
    expected.sort();
    assert_eq!(objects, expected);
    for object in &buffers.objects {
        let index = buffers.idx(object.pos).unwrap();
        assert_eq!(object.cell.color, buffers.current[index].color);
        assert_eq!(object.position, object.pos.as_vec2());
    }
}

#[test]
fn objects_behind_a_portal_are_drawn_where_they_are_seen() {
    use crate::foundation::fov::ViewSample;
    use crate::foundation::portal::CellTransform;

    let mut app = test_app::headless();
    app.insert_resource(DynamicLight::sized(64))
        .insert_resource(RenderBuffers::new(8, 8));
    // The player at (1, 1) sees (2, 1) directly, and (3, 1) and (4, 1) through
    // a portal that shows map cells 4 rows down.
    let through = CellTransform::translation(IVec2::new(0, 4));
    let sample = |delta: IVec2, transform: CellTransform| ViewSample {
        delta,
        world: transform.apply(IVec2::new(1, 1) + delta),
        transform,
        value: 1.0,
        portal: false,
    };
    let mut view = PlayerView::with_radius(4);
    view.pos = IVec2::new(1, 1);
    view.samples = vec![
        sample(IVec2::ZERO, CellTransform::IDENTITY),
        sample(IVec2::new(1, 0), CellTransform::IDENTITY),
        sample(IVec2::new(2, 0), through),
        sample(IVec2::new(3, 0), through),
    ];
    let seen = Vis::VISIBLE | Vis::KNOWN;
    app.world_mut().spawn((
        Player(0),
        Pos(IVec2::new(1, 1)),
        Speed::default(),
        view,
        visibility(&[
            (IVec2::new(1, 1), seen),
            (IVec2::new(2, 1), seen),
            (IVec2::new(3, 5), seen),
            (IVec2::new(4, 5), seen),
        ]),
    ));
    // An enemy at map (4, 5), moving in from (4, 4).
    let enemy = app
        .world_mut()
        .spawn((
            Pos(IVec2::new(4, 5)),
            Speed::default(),
            Glyph::new('e', 1, RED),
            AnimatedPos {
                position: Vec2::new(4.0, 4.5),
                ..AnimatedPos::default()
            },
        ))
        .id();
    app.world_mut().run_system_once(compose_frame).unwrap();
    let buffers = app.world().resource::<RenderBuffers>();

    let frame = |p: IVec2| buffers.current[buffers.idx(p).unwrap()].ch;
    assert_eq!(frame(IVec2::new(4, 1)), 'e', "drawn where it is seen");
    assert_eq!(
        frame(IVec2::new(3, 1)),
        '.',
        "seen floor through the portal"
    );
    assert_ne!(frame(IVec2::new(4, 5)), 'e', "not at its own map cell");
    let drawn = buffers
        .objects
        .iter()
        .find(|object| object.entity == enemy)
        .expect("enemy drawn");
    assert_eq!((drawn.instance, drawn.pos), (0, IVec2::new(4, 1)));
    assert_eq!(drawn.position, Vec2::new(4.0, 0.5), "its motion maps too");
    assert_eq!(
        buffers.seen[buffers.idx(IVec2::new(4, 1)).unwrap()],
        Some(SeenCell {
            world: IVec2::new(4, 5),
            transform: through,
            portal: false,
        })
    );
}

#[test]
fn objects_behind_a_turning_portal_are_drawn_turned() {
    use crate::foundation::fov::ViewSample;
    use crate::foundation::portal::CellTransform;

    let mut app = test_app::headless();
    app.insert_resource(DynamicLight::sized(64))
        .insert_resource(RenderBuffers::new(8, 8));
    // The player at (1, 1) looks east through a portal that turns the view
    // a quarter turn: frame cells (3, 1) and (4, 1) show map cells (5, 5)
    // and (5, 4), so east in the frame is north on the map.
    let through = CellTransform {
        quarters: 1,
        offset: IVec2::new(4, 8),
    };
    assert_eq!(through.apply(IVec2::new(3, 1)), IVec2::new(5, 5));
    assert_eq!(through.apply(IVec2::new(4, 1)), IVec2::new(5, 4));
    let sample = |delta: IVec2, transform: CellTransform| ViewSample {
        delta,
        world: transform.apply(IVec2::new(1, 1) + delta),
        transform,
        value: 1.0,
        portal: false,
    };
    let mut view = PlayerView::with_radius(4);
    view.pos = IVec2::new(1, 1);
    view.samples = vec![
        sample(IVec2::ZERO, CellTransform::IDENTITY),
        sample(IVec2::new(1, 0), CellTransform::IDENTITY),
        sample(IVec2::new(2, 0), through),
        sample(IVec2::new(3, 0), through),
    ];
    app.world_mut().spawn((
        Player(0),
        Pos(IVec2::new(1, 1)),
        Speed::default(),
        view,
        visibility(&[(IVec2::new(1, 1), Vis::VISIBLE | Vis::KNOWN)]),
    ));
    // An enemy halfway through a step north, from (5, 5) to (5, 4).
    let enemy = app
        .world_mut()
        .spawn((
            Pos(IVec2::new(5, 4)),
            Speed::default(),
            Glyph::new('e', 1, RED),
            AnimatedPos {
                position: Vec2::new(5.0, 4.5),
                ..AnimatedPos::default()
            },
        ))
        .id();
    app.world_mut().run_system_once(compose_frame).unwrap();
    let buffers = app.world().resource::<RenderBuffers>();
    let drawn = buffers
        .objects
        .iter()
        .find(|object| object.entity == enemy)
        .expect("enemy drawn");
    assert_eq!(drawn.pos, IVec2::new(4, 1));
    // Its step north on the map is a step east in the frame...
    assert!(drawn.position.distance(Vec2::new(3.5, 1.0)) < 1e-5);
    // ...and its glyph is drawn turned back the other way, three quarter
    // turns, so shapes line up with the frame.
    assert_eq!(drawn.quarters, 3);
}

#[test]
fn an_object_seen_twice_is_drawn_twice() {
    use crate::foundation::fov::ViewSample;
    use crate::foundation::portal::CellTransform;

    let mut app = test_app::headless();
    app.insert_resource(DynamicLight::sized(64))
        .insert_resource(RenderBuffers::new(8, 8));
    // Frame cells (2, 1) and (5, 1) both show map cell (2, 1).
    let mut view = PlayerView::with_radius(4);
    view.pos = IVec2::new(1, 1);
    let back = CellTransform::translation(IVec2::new(-3, 0));
    view.samples = vec![
        ViewSample {
            delta: IVec2::new(1, 0),
            world: IVec2::new(2, 1),
            transform: CellTransform::IDENTITY,
            value: 1.0,
            portal: false,
        },
        ViewSample {
            delta: IVec2::new(4, 0),
            world: IVec2::new(2, 1),
            transform: back,
            value: 1.0,
            portal: false,
        },
    ];
    app.world_mut().spawn((
        Player(0),
        Pos(IVec2::new(1, 1)),
        view,
        visibility(&[(IVec2::new(2, 1), Vis::VISIBLE | Vis::KNOWN)]),
    ));
    app.world_mut()
        .spawn((Pos(IVec2::new(2, 1)), Glyph::new('k', 0, YELLOW)));
    app.world_mut().run_system_once(compose_frame).unwrap();
    let buffers = app.world().resource::<RenderBuffers>();
    let mut drawn: Vec<(u16, IVec2)> = buffers
        .objects
        .iter()
        .map(|object| (object.instance, object.pos))
        .collect();
    drawn.sort_by_key(|(_, pos)| pos.x);
    assert_eq!(drawn.len(), 2);
    assert_eq!(drawn[0].1, IVec2::new(2, 1));
    assert_eq!(drawn[1].1, IVec2::new(5, 1));
    assert_ne!(drawn[0].0, drawn[1].0, "each place is its own instance");
}

#[test]
fn reveal_shows_what_the_player_cannot_see() {
    let mut app = test_app::headless();
    app.insert_resource(DynamicLight::sized(64))
        .insert_resource(RenderBuffers::new(8, 8))
        .insert_resource(RevealAll);
    let mut view = PlayerView::with_radius(4);
    view.pos = IVec2::new(1, 1);
    app.world_mut()
        .spawn((Player(0), Pos(IVec2::new(1, 1)), view, visibility(&[])));
    app.world_mut().spawn((
        Pos(IVec2::new(6, 6)),
        Speed::default(),
        Glyph::new('e', 1, RED),
    ));
    app.world_mut().run_system_once(compose_frame).unwrap();
    let buffers = app.world().resource::<RenderBuffers>();
    assert_eq!(
        buffers.current[buffers.idx(IVec2::new(6, 6)).unwrap()].ch,
        'e'
    );
    assert_eq!(
        buffers.current[buffers.idx(IVec2::new(5, 6)).unwrap()].ch,
        '.'
    );
}

#[test]
fn a_child_goes_with_its_parent_even_into_a_portal_wall() {
    use crate::foundation::fov::ViewSample;
    use crate::foundation::portal::CellTransform;

    let mut app = test_app::headless();
    app.insert_resource(DynamicLight::sized(64))
        .insert_resource(RenderBuffers::new(8, 8));
    // The player at (2, 1) faces a portal wall at (3, 1), which shows map
    // cell (5, 5) beyond it. Their marker is bound one cell ahead, in the
    // portal wall's own cell.
    let through = CellTransform::translation(IVec2::new(2, 4));
    let mut view = PlayerView::with_radius(4);
    view.pos = IVec2::new(2, 1);
    view.samples = vec![
        ViewSample {
            delta: IVec2::ZERO,
            world: IVec2::new(2, 1),
            transform: CellTransform::IDENTITY,
            value: 1.0,
            portal: false,
        },
        ViewSample {
            delta: IVec2::X,
            world: IVec2::new(5, 5),
            transform: through,
            value: 1.0,
            portal: false,
        },
    ];
    let seen = Vis::VISIBLE | Vis::KNOWN;
    let player = app
        .world_mut()
        .spawn((
            Player(0),
            Pos(IVec2::new(2, 1)),
            Speed::default(),
            Glyph::new('@', 1, WHITE),
            view,
            visibility(&[(IVec2::new(2, 1), seen), (IVec2::new(5, 5), seen)]),
        ))
        .id();
    let marker = app
        .world_mut()
        .spawn((
            Pos(IVec2::new(3, 1)),
            Glyph::new('►', 0, WHITE),
            BoundTo {
                parent: player,
                offset: IVec2::X,
                offset_dir: IVec2::X,
            },
        ))
        .id();
    app.world_mut().run_system_once(compose_frame).unwrap();
    let buffers = app.world().resource::<RenderBuffers>();
    let drawn = buffers
        .objects
        .iter()
        .find(|object| object.entity == marker)
        .expect("the marker is drawn with its player");
    assert_eq!((drawn.pos, drawn.instance), (IVec2::new(3, 1), 0));
}

#[test]
fn the_frame_window_keeps_each_position_in_its_slot_as_it_scrolls() {
    let mut buffers = RenderBuffers::following(IVec2::new(6, 4), 64);
    buffers.centre_on(IVec2::new(10, 10));
    assert_eq!(buffers.origin, IVec2::new(7, 8));
    for index in 0..buffers.current.len() {
        assert_eq!(buffers.idx(buffers.pos_of(index)), Some(index));
    }
    assert_eq!(buffers.idx(IVec2::new(6, 10)), None, "left of the window");
    let slot = buffers.idx(IVec2::new(9, 9)).unwrap();
    // A step right scrolls the window; positions still in it keep slots.
    buffers.centre_on(IVec2::new(11, 10));
    assert_eq!(buffers.idx(IVec2::new(9, 9)), Some(slot));
    assert_eq!(buffers.idx(IVec2::new(7, 9)), None, "scrolled out");
    for index in 0..buffers.current.len() {
        assert_eq!(buffers.idx(buffers.pos_of(index)), Some(index));
    }
}

#[test]
fn what_is_seen_past_the_map_edge_is_drawn() {
    use crate::foundation::fov::ViewSample;
    use crate::foundation::portal::CellTransform;

    let mut app = test_app::headless();
    app.insert_resource(DynamicLight::sized(64))
        .insert_resource(RenderBuffers::following(IVec2::new(9, 9), 64));
    // At (1, 1), looking west through a portal: frame cell (-2, 1), off the
    // 8x8 map, shows map cell (5, 5).
    let through = CellTransform::translation(IVec2::new(7, 4));
    let mut view = PlayerView::with_radius(4);
    view.pos = IVec2::new(1, 1);
    view.samples = vec![ViewSample {
        delta: IVec2::new(-3, 0),
        world: IVec2::new(5, 5),
        transform: through,
        value: 1.0,
        portal: false,
    }];
    app.world_mut()
        .spawn((Player(0), Pos(IVec2::new(1, 1)), view, visibility(&[])));
    app.world_mut().spawn((
        Pos(IVec2::new(5, 5)),
        Speed::default(),
        Glyph::new('e', 1, RED),
    ));
    app.world_mut().run_system_once(compose_frame).unwrap();
    let buffers = app.world().resource::<RenderBuffers>();
    assert_eq!(buffers.origin, IVec2::new(-3, -3), "centred on the player");
    let off_map = buffers.idx(IVec2::new(-2, 1)).expect("in the window");
    assert_eq!(buffers.current[off_map].ch, 'e');
    let drawn = buffers.objects.iter().find(|o| o.cell.ch == 'e').unwrap();
    assert_eq!(drawn.pos, IVec2::new(-2, 1));
}

#[test]
fn portals_show_their_threshold_and_their_walls() {
    use super::frame::{PORTAL_COLOR, PORTAL_GLYPH, REMEMBERED_PORTAL_COLOR};
    use crate::foundation::fov::ViewSample;
    use crate::foundation::portal::{CellTransform, PortalFace};

    let mut app = test_app::headless();
    app.insert_resource(DynamicLight::sized(64))
        .insert_resource(RenderBuffers::new(8, 8));
    // Portal walls at (3, 1), open to the west, and at (5, 4), whose open
    // side the player does not see; a plain wall at (3, 2). The player at
    // (1, 1) looks through (3, 1) onto map cells 4 rows down, sees the wall
    // at (5, 4) side-on, and only remembers a third portal wall at (6, 6).
    let through = CellTransform::translation(IVec2::new(0, 4));
    let face = PortalFace {
        side: IVec2::NEG_X,
        through,
    };
    for p in [IVec2::new(3, 1), IVec2::new(5, 4), IVec2::new(6, 6)] {
        app.world_mut()
            .resource_mut::<MapGrid>()
            .set_portal(p, Some(face));
    }
    let walls: Vec<Entity> = [
        IVec2::new(3, 1),
        IVec2::new(3, 2),
        IVec2::new(5, 4),
        IVec2::new(6, 6),
    ]
    .into_iter()
    .map(|p| {
        app.world_mut()
            .spawn((Pos(p), Glyph::new('#', 1, GRAY)))
            .id()
    })
    .collect();
    let sample = |delta: IVec2, transform: CellTransform, portal: bool| ViewSample {
        delta,
        world: transform.apply(IVec2::new(1, 1) + delta),
        transform,
        value: 1.0,
        portal,
    };
    let mut view = PlayerView::with_radius(6);
    view.pos = IVec2::new(1, 1);
    view.samples = vec![
        sample(IVec2::ZERO, CellTransform::IDENTITY, false),
        sample(IVec2::new(1, 0), CellTransform::IDENTITY, false),
        // The threshold: the portal wall's cell, showing (3, 5).
        sample(IVec2::new(2, 0), through, true),
        sample(IVec2::new(3, 0), through, false),
        sample(IVec2::new(2, 1), CellTransform::IDENTITY, false),
        sample(IVec2::new(4, 3), CellTransform::IDENTITY, false),
    ];
    let seen = Vis::VISIBLE | Vis::KNOWN;
    app.world_mut().spawn((
        Player(0),
        Pos(IVec2::new(1, 1)),
        Speed::default(),
        view,
        visibility(&[
            (IVec2::new(1, 1), seen),
            (IVec2::new(2, 1), seen),
            (IVec2::new(3, 2), seen),
            (IVec2::new(5, 4), seen),
            (IVec2::new(6, 6), Vis::KNOWN),
        ]),
    ));
    app.world_mut().run_system_once(compose_frame).unwrap();
    let buffers = app.world().resource::<RenderBuffers>();
    let cell = |p: IVec2| buffers.current[buffers.idx(p).unwrap()];

    let threshold = cell(IVec2::new(3, 1));
    assert_eq!(
        (threshold.ch, threshold.color),
        (PORTAL_GLYPH, PORTAL_COLOR)
    );
    assert_eq!(cell(IVec2::new(4, 1)).ch, '.', "the floor beyond it");
    assert_eq!(cell(IVec2::new(5, 4)).color, PORTAL_COLOR, "seen side-on");
    assert_eq!(
        cell(IVec2::new(6, 6)).color,
        REMEMBERED_PORTAL_COLOR,
        "remembered"
    );
    assert_ne!(cell(IVec2::new(3, 2)).color, PORTAL_COLOR, "a plain wall");
    // The wall objects carry the colour their cell got.
    let color_of = |wall: Entity| {
        buffers
            .objects
            .iter()
            .find(|object| object.entity == wall)
            .map(|object| object.cell.color)
    };
    assert_eq!(color_of(walls[2]), Some(PORTAL_COLOR));
    assert_eq!(color_of(walls[0]), None, "looked through, not drawn");
}

#[test]
fn particles_in_sight_are_listed_where_they_are_and_strokes_keep_their_way() {
    let mut app = test_app::headless();
    app.insert_resource(DynamicLight::sized(64))
        .insert_resource(RenderBuffers::new(8, 8))
        .insert_resource(RevealAll);
    let mut view = PlayerView::with_radius(4);
    view.pos = IVec2::new(1, 1);
    app.world_mut()
        .spawn((Player(0), Pos(IVec2::new(1, 1)), view, visibility(&[])));
    let particle = |position: Vec2, stroke: Option<Vec2>| Particle {
        position,
        velocity: Vec2::ZERO,
        drag: 0.0,
        age: 0.0,
        life: 1.0,
        hold: 1.0,
        ch: '.',
        stroke,
        color: RED,
        end_color: RED,
    };
    app.world_mut()
        .spawn(particle(Vec2::new(5.3, 4.0), Some(Vec2::Y)));
    // Not yet appeared, and past the map's edge: neither is drawn.
    app.world_mut().spawn(Particle {
        age: -0.5,
        ..particle(Vec2::new(3.0, 3.0), None)
    });
    app.world_mut().spawn(particle(Vec2::new(-1.5, 3.0), None));
    app.world_mut().run_system_once(compose_frame).unwrap();
    app.world_mut().run_system_once(compose_effects).unwrap();
    let effects = &app.world().resource::<RenderBuffers>().effects;
    assert_eq!(effects.len(), 1);
    assert_eq!(effects[0].position, Vec2::new(5.3, 4.0));
    assert_eq!(effects[0].stroke, Some(Vec2::Y));
}

#[test]
fn a_marks_arrow_is_drawn_where_a_body_ends_up_and_its_slam_beyond_once_planted() {
    let mut app = test_app::headless();
    app.insert_resource(DynamicLight::sized(64))
        .insert_resource(RenderBuffers::new(8, 8))
        .insert_resource(RevealAll);
    let mut view = PlayerView::with_radius(4);
    view.pos = IVec2::new(1, 1);
    app.world_mut()
        .spawn((Player(0), Pos(IVec2::new(1, 1)), view, visibility(&[])));
    let mark = CellMark {
        ground: RenderCell {
            ch: 'x',
            color: RED,
            depth: 0,
        },
        tint: RED,
        delay: 0.0,
        sent: None,
    };
    let cell = IVec2::new(4, 3);
    let up = |to: i32, slams| Sent {
        to: IVec2::new(0, -to),
        way: IVec2::NEG_Y,
        slams,
    };
    app.insert_resource(CellMarks(vec![
        // Two cells up, then into something.
        (cell, mark.sending(up(2, true))),
        // Not planted yet: nothing.
        (IVec2::new(5, 5), mark.after(1.0).sending(up(1, false))),
        // Nothing sent: nothing.
        (IVec2::new(2, 2), mark),
    ]));
    let ages = [
        (cell, 0.5),
        (IVec2::new(5, 5), 0.5),
        (IVec2::new(2, 2), 0.5),
    ];
    app.insert_resource(MarkAges(ages.into_iter().collect()));
    app.world_mut().run_system_once(compose_frame).unwrap();
    app.world_mut().run_system_once(compose_effects).unwrap();
    app.world_mut()
        .run_system_once(compose_mark_arrows)
        .unwrap();
    let effects = &app.world().resource::<RenderBuffers>().effects;
    assert_eq!(effects.len(), 2);
    assert_eq!(effects[0].position, Vec2::new(4.0, 1.0));
    assert_eq!(effects[0].arrow.map(arrow_glyph), Some('↑'));
    assert_eq!(
        (effects[1].position, effects[1].arrow),
        (Vec2::new(4.0, 0.0), None)
    );
    assert_eq!(effects[1].ch, SLAM_GLYPH);
}
