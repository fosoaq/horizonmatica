// `/horizonmatica ...` and `/hm ...`, run on the client before the server sees them.
fn horizonmatica_command(game: &mut Game<'_>, command: &str, ran: &mut bool) {
    if !*ran
        && crate::game::horizonmatica_compat::Compat::native_on(game, crate::game::horizonmatica_game::ID)
        && crate::game::horizonmatica_game::command(game, command)
    {
        *ran = true;
    }
}
