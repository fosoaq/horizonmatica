// The game's host methods our glue was written against (Horizon 9f42064), kept by their
// old names over what this build has (0b14f8a renamed them or dropped them). A support
// module of the game, child of `game`; the glue imports the trait (`use ...::Compat as _`).
// One copy per mod (`src/compat.rs`), identical: this file is its own original now.
use super::{Game, Screen};
use horizon_client::hud::HudBatch;
use horizon_client::text::Text;

pub(crate) trait Compat {
    /// The mod is turned on (Options > Mods).
    fn native_on(&self, mod_id: &str) -> bool;
    /// The player plays: no screen, title, sign or book in the way.
    fn native_playing(&self) -> bool;
    /// A line over the hotbar (the action bar).
    fn native_client_action_bar(&mut self, text: Text, animate: bool);
    /// Where the mouse is, in GUI pixels.
    fn native_cursor(&self) -> [f32; 2];
    /// The mod whose own screen is open, if one is.
    fn native_mod_screen(&self) -> Option<&str>;
    /// Opens mod `mod_id`'s own screen over the world; false when it can't.
    fn native_mod_screen_open(&mut self, mod_id: &str) -> bool;
    /// Closes mod `mod_id`'s own screen, if it is open.
    fn native_mod_screen_close(&mut self, mod_id: &str);
    /// A line of text at `at` in GUI pixels, opaque `rgb` (the old `native_text`: this build's
    /// takes ARGB and draws nothing with alpha 0).
    fn native_text_rgb(&self, batch: &mut HudBatch, text: &str, at: [f32; 2], rgb: u32, shadow: bool);
    /// The width of `text` in GUI pixels (the old `native_text_width`).
    fn native_text_width_of(&self, text: &str) -> f32;
}

impl Compat for Game<'_> {
    fn native_on(&self, mod_id: &str) -> bool {
        self.on(mod_id)
    }
    fn native_playing(&self) -> bool {
        self.screen == Screen::Playing && self.title.is_none() && self.sign_edit.is_none() && self.book.is_none()
    }
    fn native_client_action_bar(&mut self, text: Text, animate: bool) {
        self.titles.set_overlay(text, animate);
    }
    fn native_cursor(&self) -> [f32; 2] {
        self.cursor()
    }
    fn native_mod_screen(&self) -> Option<&str> {
        self.mod_screen()
    }
    fn native_mod_screen_open(&mut self, mod_id: &str) -> bool {
        self.mod_screen_open(mod_id)
    }
    fn native_mod_screen_close(&mut self, mod_id: &str) {
        self.mod_screen_close(mod_id)
    }
    fn native_text_rgb(&self, batch: &mut HudBatch, text: &str, at: [f32; 2], rgb: u32, shadow: bool) {
        self.native_text(batch, text, at, 0xFF00_0000 | rgb, shadow)
    }
    fn native_text_width_of(&self, text: &str) -> f32 {
        HudBatch::text_width(&self.gui.atlas, text)
    }
}
