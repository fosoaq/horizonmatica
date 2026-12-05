//! Horizonmatica's own crate. The mod's logic needs the game's types, so it lives in support
//! modules of the game (`game.rs`, `menus_game.rs`, `bridge.rs`) and the mixin helpers
//! (`mixins/`); this crate holds what they share that the game's crates cannot hand each other:
//! the game-free crates (`core`: formats, transforms, verifier, printer planning; `menus`: the
//! menu schema), re-exported, and the hand-off of the overlay's drawing to the render library.
pub use horizonmatica_core as core;
pub use horizonmatica_menus as menus;

/// The overlay's drawing, between the game (`bridge.rs`, which knows the scene and installs
/// its draw here) and the render library's `world_drawn` row (`mixins/world_drawn.rs`, which
/// cannot see the game's modules). The pointer is a `&mut render_slots::WorldDrawn`, alive for
/// the call.
pub mod render {
    use std::sync::OnceLock;

    static WORLD_DRAWN: OnceLock<fn(*mut ())> = OnceLock::new();

    /// The game's draw; the first one set stays.
    pub fn set_world_drawn(draw: fn(*mut ())) {
        let _ = WORLD_DRAWN.set(draw);
    }

    /// The world is drawn: the overlay goes on top, once the game installed its draw.
    pub fn world_drawn(world: *mut ()) {
        if let Some(draw) = WORLD_DRAWN.get() {
            draw(world);
        }
    }
}

#[derive(Default)]
struct Mod;

#[mod_api::horizon_mod]
impl mod_api::Hooks for Mod {}
