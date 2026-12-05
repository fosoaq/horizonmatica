// Each frame: keeps the renderer's options in step and clears it outside a world.
fn horizonmatica_frame(game: &mut Game<'_>) {
    crate::game::horizonmatica_game::frame(game);
}
