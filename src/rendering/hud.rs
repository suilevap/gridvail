//! Player-facing status and controls shared by both views.

use std::fmt::Write;

use bevy::prelude::*;

use super::extruded::ExtrudedWalls;
use crate::animation::MotionStyle;
use crate::camera::CameraOperator;
use crate::model::*;

pub(super) const INK: Color = Color::srgb_u8(20, 15, 18);
pub(super) const RULE: Color = Color::srgb_u8(94, 46, 45);
pub(super) const BONE: Color = Color::srgb_u8(244, 226, 198);
pub(super) const EMBER: Color = Color::srgb_u8(255, 90, 75);
const ASH: Color = Color::srgb_u8(191, 173, 165);
const GOLD: Color = Color::srgb_u8(255, 197, 86);

#[derive(Component)]
pub(super) enum Field {
    Health,
    Keys,
    Title,
    Enemies,
    Turn,
    Hints,
}

pub(super) fn spawn(commands: &mut Commands, camera: Entity, font: Handle<Font>) {
    let bar = Node {
        position_type: PositionType::Absolute,
        width: Val::Percent(100.0),
        padding: UiRect::axes(Val::Vw(2.0), Val::Px(13.0)),
        align_items: AlignItems::Center,
        ..default()
    };

    commands
        .spawn((
            UiTargetCamera(camera),
            Node {
                top: Val::Px(0.0),
                border: UiRect::bottom(Val::Px(1.0)),
                justify_content: JustifyContent::SpaceBetween,
                ..bar.clone()
            },
            BackgroundColor(INK),
            BorderColor::all(RULE),
        ))
        .with_children(|row| {
            for (field, color, pixels) in [
                (Field::Health, EMBER, true),
                (Field::Keys, GOLD, true),
                (Field::Title, BONE, true),
                (Field::Enemies, ASH, false),
                (Field::Turn, BONE, false),
            ] {
                let mut style = TextFont {
                    font_size: FontSize::Px(16.0),
                    ..default()
                };
                if pixels {
                    style.font = font.clone().into();
                }
                row.spawn((
                    field,
                    Text::new(String::with_capacity(64)),
                    style,
                    TextColor(color),
                ));
            }
        });

    commands.spawn((
        UiTargetCamera(camera),
        Field::Hints,
        Node {
            bottom: Val::Px(0.0),
            border: UiRect::top(Val::Px(1.0)),
            ..bar
        },
        BackgroundColor(INK),
        BorderColor::all(RULE),
        Text::new(String::with_capacity(160)),
        TextLayout::justify(Justify::Center),
        TextFont {
            font_size: FontSize::Px(14.0),
            ..default()
        },
        TextColor(ASH),
    ));
}

// Keep the same text buffers between turns. Only changed fields need
// layout, even while the player or camera is moving.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn update(
    turn: Res<TurnState>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    players: Query<(Option<&Inventory>, Option<&Health>), With<Player>>,
    keys: Query<(), With<Key>>,
    enemies: Query<(), (With<Enemy>, Without<DestroyRequested>)>,
    motion: Option<Res<MotionStyle>>,
    operator: Option<Res<CameraOperator>>,
    scheme: Option<Res<ControlScheme>>,
    extruded: Option<Res<ExtrudedWalls>>,
    mut fields: Query<(&Field, &mut Text, &mut Node)>,
    mut drawn: Local<String>,
) {
    let width = windows.single().map_or(1100.0, Window::width);
    let (inventory, health) = players.iter().next().unwrap_or_default();
    let held = inventory.map_or(0, |items| {
        items.0.iter().filter(|&&item| keys.contains(item)).count()
    });
    for (field, mut text, mut node) in &mut fields {
        drawn.clear();
        match field {
            Field::Health => {
                if let Some(health) = health {
                    write!(drawn, "♥ {}/{}", health.hp, health.max).unwrap();
                }
            }
            Field::Keys if width >= 720.0 => write!(drawn, "♀ KEYS {held}").unwrap(),
            Field::Keys => write!(drawn, "♀ {held}").unwrap(),
            Field::Title if width >= 720.0 => drawn.push_str("◆ GRIDVAIL ◆"),
            Field::Enemies if width >= 480.0 => {
                write!(drawn, "ENEMIES  {}", enemies.iter().count()).unwrap()
            }
            Field::Turn => write!(drawn, "TURN  {:04}", turn.tick).unwrap(),
            Field::Hints => match scheme.as_deref().copied().unwrap_or_default() {
                ControlScheme::Touch => drawn.push_str(
                    "Swipe to step  /  Hold to walk or aim  /  Pinch to zoom  /  Twist to turn",
                ),
                ControlScheme::Keyboard if width < 560.0 => {
                    drawn.push_str("[WASD] Move   [Esc] Settings")
                }
                ControlScheme::Keyboard => {
                    drawn.push_str("[WASD / arrows] Move   [Q/E] Turn   [Z/X] Zoom");
                    if extruded.is_some() && width >= 1120.0 {
                        drawn.push_str(" or wheel");
                    }
                    if width >= 960.0 {
                        write!(
                            drawn,
                            "   [M] Motion: {}   [N] Portals: {}",
                            motion.as_ref().map_or("off", |m| m.name()),
                            operator.as_ref().map_or("off", |o| o.portal_turn.name())
                        )
                        .unwrap();
                    }
                    drawn.push_str("   [Esc] Settings");
                }
            },
            _ => {}
        }
        let display = if drawn.is_empty() {
            Display::None
        } else {
            Display::Flex
        };
        if node.display != display {
            node.display = display;
        }
        if text.0 != *drawn {
            text.0.clone_from(&drawn);
        }
    }
}
