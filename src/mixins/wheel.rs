// The mouse wheel while playing: in move mode it moves the schematic (and is kept from the hotbar).
fn horizonmatica_wheel(game: &mut Game<'_>, scroll: [f64; 2], canceled: &mut bool) {
    if !*canceled {
        crate::game::horizonmatica_game::wheel(game, scroll[1] as f32, canceled);
    }
}
