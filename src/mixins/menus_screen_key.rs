// horizon-menus: a key on horizonmatica's menu screen (the game's handling skipped while it is open).
fn horizonmatica_screen_key(game: &mut Game<'_>, event: &winit::event::KeyEvent) -> std::ops::ControlFlow<()> {
    crate::game::horizonmatica_menus::hook_key(game, event)
}
