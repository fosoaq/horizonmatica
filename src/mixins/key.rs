// The mod's keys (repeats are not keys).
fn horizonmatica_key(game: &mut Game<'_>, key: &str, action: mod_api::KeyAction) {
    let pressed = match action {
        mod_api::KeyAction::Press => true,
        mod_api::KeyAction::Release => false,
        _ => return,
    };
    crate::game::horizonmatica_game::key(game, key, pressed);
}
