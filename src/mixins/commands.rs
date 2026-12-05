// The client's own commands: `/horizonmatica` and `/hm`, so chat colours, completes and lists them.
fn horizonmatica_commands(commands: &mut Vec<mod_api::Command>) {
    for name in ["horizonmatica", "hm"] {
        commands.push(mod_api::Command::new(name));
    }
}
