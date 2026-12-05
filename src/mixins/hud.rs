// The info box and the material list.
fn horizonmatica_hud(
    game: &Game<'_>,
    batch: &mut horizon_client::hud::HudBatch,
    corners: &mut horizon_client::extras_hud::Corners,
) {
    crate::game::horizonmatica_game::hud(game, batch, corners);
}
