//! PavEcsGame Lite Bevy port (library root; the window binary is thin).

// Desktop only: a browser page cannot serve the agent API.
#[cfg(not(target_family = "wasm"))]
pub mod agent_api;
pub mod ai;
pub mod animation;
pub mod app;
pub mod camera;
pub mod choreography;
pub mod combat;
pub mod content;
pub mod cues;
pub mod damage;
#[cfg(feature = "windowed")]
pub mod debug_ui;
pub mod effects;
pub mod foundation;
pub mod layout;
pub mod lighting;
pub mod locomotion;
pub mod model;
pub mod navigation;
pub mod presentation;
#[cfg(feature = "windowed")]
pub mod rendering;
pub mod schedule;
pub mod service;
pub mod simulation;
#[cfg(feature = "windowed")]
pub mod touch;
pub mod transition;
pub mod vision;
