// Each game tick: verifier scan, overlay rebuild, printer.
fn horizonmatica_tick(game: &mut Game<'_>) {
    crate::game::horizonmatica_game::tick(game);
}
