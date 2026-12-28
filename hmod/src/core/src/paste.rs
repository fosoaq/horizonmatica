//! Pasting a placement with commands, for a player allowed to use them (creative, an op, a
//! single player world with cheats on), as Litematica's paste does: what goes to the server.
//!
//! A row of cells (one y and z, x rising) becomes `fill` for each run of one state over
//! neighbouring cells and `setblock` for a cell alone. A block entity's data follows as
//! `data merge block`, so a block whose data the game refuses is still placed.

use crate::nbt::Tag;
use std::collections::BTreeMap;
use std::fmt::Write;

/// The longest command a server takes (`ServerboundChatCommandPacket`: 32767 characters).
pub const MAX_COMMAND: usize = 32_767;

/// The longest run one `fill` covers (well under `max_block_modifications`, 32768 at first).
pub const MAX_RUN: i32 = 4096;

/// The commands for one row at `y`, `z`: `cells` are (x, state as `name[k=v,...]`) with x rising.
pub fn row_commands(y: i32, z: i32, cells: &[(i32, String)]) -> Vec<String> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < cells.len() {
        let (x0, state) = (&cells[i].0, &cells[i].1);
        let mut j = i + 1;
        while j < cells.len() && cells[j].1 == *state && cells[j].0 == cells[j - 1].0 + 1 && cells[j].0 - x0 < MAX_RUN {
            j += 1;
        }
        let x1 = cells[j - 1].0;
        if x1 == *x0 {
            out.push(format!("setblock {x0} {y} {z} {state}"));
        } else {
            out.push(format!("fill {x0} {y} {z} {x1} {y} {z} {state}"));
        }
        i = j;
    }
    out
}

/// `state` as it goes into a command, or None when its name or a property holds anything
/// outside the grammar of ids and property values (a `{`, a space, a `]`...): a command is
/// built from it, so nothing but the state itself may get in.
pub fn command_state(state: &crate::BlockState) -> Option<String> {
    let id = |s: &str| {
        !s.is_empty()
            && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-' | b'.' | b'/'))
    };
    let (namespace, path) = state.name.split_once(':')?;
    if !id(namespace) || !id(path) || namespace.contains('/') {
        return None;
    }
    let word = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
    if !state.properties.iter().all(|(k, v)| word(k) && word(v)) {
        return None;
    }
    Some(state.to_string_full())
}

/// Blocks that run commands or load structures: no string anywhere in pasted data may name one
/// (an item carrying their data as `block_entity_data`, say). Without the namespace.
const COMMAND_RUNNERS: [&str; 5] =
    ["command_block", "chain_command_block", "repeating_command_block", "structure_block", "jigsaw"];

/// The only blocks that get data from a schematic (their name without the namespace, exactly or
/// as the end after `_`): what holds items, text or looks. Spawners, beehives (entities inside),
/// command and structure blocks and everything else are placed without data.
const DATA_BLOCKS: [&str; 22] = [
    "chest",
    "barrel",
    "shulker_box",
    "hopper",
    "dispenser",
    "dropper",
    "furnace",
    "smoker",
    "brewing_stand",
    "chiseled_bookshelf",
    "decorated_pot",
    "crafter",
    "campfire",
    "lectern",
    "jukebox",
    "sign",
    "banner",
    "skull",
    "head",
    "beacon",
    "enchanting_table",
    "bell",
];

/// Text components a game works out when it shows them (from entities, scores, other data):
/// never in pasted data. Matched as words anywhere in a key or string, however quoted.
const RESOLVED_TEXT: [&str; 4] = ["selector", "score", "nbt", "interpret"];

fn path_of(name: &str) -> String {
    let name = name.trim().to_ascii_lowercase();
    name.rsplit_once(':').map_or(name.clone(), |(_, p)| p.to_string())
}

/// Whether the block `block` (the name of the state that stands at the cell, as the game's
/// registry gives it) may get `data` (as [`block_entity_data`] gives it) with an op's
/// permission. A schematic is someone else's file, so this allows rather than forbids: the
/// block must be one of [`DATA_BLOCKS`] (the block decides, not the data's own `id`, which is
/// left out of the command), and inside nothing may name a command or structure block, hold a
/// `Command`, a click event of any kind, a text worked out on showing ([`RESOLVED_TEXT`]), or a
/// `\u` escape (so JSON text can't spell any of these in a way this doesn't see).
pub fn safe_data(block: &str, data: &Tag) -> bool {
    let path = path_of(block);
    let allowed = DATA_BLOCKS.iter().any(|b| path == *b || path.ends_with(&format!("_{b}")));
    if !allowed || COMMAND_RUNNERS.contains(&path.as_str()) {
        return false;
    }
    fn text_ok(s: &str) -> bool {
        let lower = s.to_ascii_lowercase();
        if ["clickevent", "click_event", "run_command", "\\u"].iter().any(|w| lower.contains(w)) {
            return false;
        }
        // The words anywhere, not only as quoted keys: the game reads JSON text leniently
        // (keys bare or in single quotes), so any quoting would slip past a narrower search.
        if RESOLVED_TEXT.iter().any(|k| lower.contains(k)) {
            return false;
        }
        !COMMAND_RUNNERS.contains(&path_of(s).as_str())
    }
    fn key_ok(k: &str) -> bool {
        let lower = k.to_ascii_lowercase();
        lower != "command" && !RESOLVED_TEXT.contains(&lower.as_str()) && text_ok(k)
    }
    fn clean(t: &Tag) -> bool {
        match t {
            Tag::String(s) => text_ok(s),
            Tag::List(items) => items.iter().all(clean),
            Tag::Compound(map) => map.iter().all(|(k, v)| key_ok(k) && clean(v)),
            _ => true,
        }
    }
    clean(data)
}

/// A block entity's own data, the same for every format: Litematica and structure files keep
/// it as is, Sponge v2 next to `Pos` and `Id`, Sponge v3 in `Data` with the id in `Id`.
/// The id goes in as `id` (the data fixer needs it). None for no compound.
pub fn block_entity_data(tag: &Tag) -> Option<Tag> {
    let Tag::Compound(map) = tag else { return None };
    let id = map.get("id").or_else(|| map.get("Id")).cloned();
    let mut data: BTreeMap<String, Tag> = match map.get("Data") {
        Some(Tag::Compound(inner)) if map.contains_key("Id") => inner.clone(),
        _ => map
            .iter()
            .filter(|(k, _)| !matches!(k.as_str(), "Pos" | "Id"))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect(),
    };
    if let Some(id) = id {
        data.insert("id".into(), id);
    }
    Some(Tag::Compound(data))
}

/// `data merge block` for the block entity at `p` (world position), its data as
/// [`block_entity_data`] gives it. None when nothing is left to set, or the command would be
/// longer than a server takes.
pub fn data_command(p: [i32; 3], data: &Tag) -> Option<String> {
    let Tag::Compound(map) = data else { return None };
    // Where it is and what it is come from the block placed; the rest is its contents.
    let rest: BTreeMap<String, Tag> = map
        .iter()
        .filter(|(k, _)| !matches!(k.as_str(), "x" | "y" | "z" | "id" | "keepPacked" | "Pos" | "Id"))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    if rest.is_empty() {
        return None;
    }
    let command = format!("data merge block {} {} {} {}", p[0], p[1], p[2], snbt(&Tag::Compound(rest)));
    (command.len() <= MAX_COMMAND).then_some(command)
}

/// Stringified NBT, as `/data` and `/setblock` read it.
pub fn snbt(tag: &Tag) -> String {
    let mut out = String::new();
    write_snbt(&mut out, tag);
    out
}

fn write_snbt(out: &mut String, tag: &Tag) {
    match tag {
        Tag::Byte(v) => write!(out, "{v}b").unwrap(),
        Tag::Short(v) => write!(out, "{v}s").unwrap(),
        Tag::Int(v) => write!(out, "{v}").unwrap(),
        Tag::Long(v) => write!(out, "{v}L").unwrap(),
        Tag::Float(v) => write!(out, "{}f", number(f64::from(*v), v.is_finite())).unwrap(),
        Tag::Double(v) => write!(out, "{}d", number(*v, v.is_finite())).unwrap(),
        Tag::String(s) => quote(out, s),
        Tag::ByteArray(v) => array(out, "B", v.iter().map(|b| format!("{b}b"))),
        Tag::IntArray(v) => array(out, "I", v.iter().map(|i| i.to_string())),
        Tag::LongArray(v) => array(out, "L", v.iter().map(|l| format!("{l}L"))),
        Tag::List(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_snbt(out, item);
            }
            out.push(']');
        }
        Tag::Compound(map) => {
            out.push('{');
            for (i, (k, v)) in map.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                if !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '+')) {
                    out.push_str(k);
                } else {
                    quote(out, k);
                }
                out.push(':');
                write_snbt(out, v);
            }
            out.push('}');
        }
    }
}

/// A float as SNBT reads it back: infinities and NaN (which SNBT has no word for) as 0.
fn number(v: f64, finite: bool) -> String {
    if finite { format!("{v:?}") } else { "0.0".into() }
}

fn quote(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
}

fn array(out: &mut String, kind: &str, items: impl Iterator<Item = String>) {
    out.push('[');
    out.push_str(kind);
    out.push(';');
    for (i, item) in items.enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&item);
    }
    out.push(']');
}

#[cfg(test)]
mod tests {
    use super::*;

    fn compound(entries: Vec<(&str, Tag)>) -> Tag {
        Tag::Compound(entries.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }

    #[test]
    fn rows_become_fills_and_setblocks() {
        let s = |x: i32, st: &str| (x, st.to_string());
        let cells = vec![
            s(0, "minecraft:stone"),
            s(1, "minecraft:stone"),
            s(2, "minecraft:stone"),
            s(4, "minecraft:stone"),
            s(5, "minecraft:dirt"),
        ];
        assert_eq!(
            row_commands(64, -3, &cells),
            vec![
                "fill 0 64 -3 2 64 -3 minecraft:stone",
                "setblock 4 64 -3 minecraft:stone",
                "setblock 5 64 -3 minecraft:dirt",
            ]
        );
        assert!(row_commands(0, 0, &[]).is_empty());
        // A run longer than one fill takes is cut.
        let long: Vec<(i32, String)> = (0..MAX_RUN + 10).map(|x| s(x, "minecraft:stone")).collect();
        let c = row_commands(0, 0, &long);
        assert_eq!(c.len(), 2);
        assert_eq!(c[0], format!("fill 0 0 0 {} 0 0 minecraft:stone", MAX_RUN - 1));
    }

    #[test]
    fn snbt_reads_back_as_written() {
        let t = compound(vec![
            (
                "Items",
                Tag::List(vec![compound(vec![
                    ("Slot", Tag::Byte(3)),
                    ("id", Tag::String("minecraft:diamond".into())),
                    ("count", Tag::Int(64)),
                ])]),
            ),
            ("odd key", Tag::String("say \"hi\"\\".into())),
            ("f", Tag::Float(1.5)),
            ("d", Tag::Double(-2.0)),
            ("l", Tag::Long(7)),
            ("s", Tag::Short(-1)),
            ("ints", Tag::IntArray(vec![1, -2])),
            ("bytes", Tag::ByteArray(vec![1])),
            ("longs", Tag::LongArray(vec![])),
        ]);
        assert_eq!(
            snbt(&t),
            r#"{Items:[{Slot:3b,count:64,id:"minecraft:diamond"}],bytes:[B;1b],d:-2.0d,f:1.5f,ints:[I;1,-2],l:7L,longs:[L;],"odd key":"say \"hi\"\\",s:-1s}"#
        );
    }

    #[test]
    fn block_entity_data_of_every_format() {
        let items = Tag::List(vec![]);
        // Litematica / structure: as is.
        let lit =
            compound(vec![("id", Tag::String("minecraft:chest".into())), ("x", Tag::Int(1)), ("Items", items.clone())]);
        assert_eq!(block_entity_data(&lit).unwrap(), lit);
        // Sponge v2: Pos and Id beside the data.
        let v2 = compound(vec![
            ("Id", Tag::String("minecraft:chest".into())),
            ("Pos", Tag::IntArray(vec![0, 0, 0])),
            ("Items", items.clone()),
        ]);
        let want = compound(vec![("id", Tag::String("minecraft:chest".into())), ("Items", items.clone())]);
        assert_eq!(block_entity_data(&v2).unwrap(), want);
        // Sponge v3: the data in Data.
        let v3 = compound(vec![
            ("Id", Tag::String("minecraft:chest".into())),
            ("Pos", Tag::IntArray(vec![0, 0, 0])),
            ("Data", compound(vec![("Items", items.clone())])),
        ]);
        assert_eq!(block_entity_data(&v3).unwrap(), want);
        assert_eq!(block_entity_data(&want).unwrap(), want, "the same again: nothing changes");
    }

    #[test]
    fn states_outside_the_grammar_never_reach_a_command() {
        use crate::BlockState;
        let ok = BlockState::new("minecraft:oak_stairs", &[("facing", "east"), ("half", "bottom")]);
        assert_eq!(command_state(&ok).unwrap(), "minecraft:oak_stairs[facing=east,half=bottom]");
        assert_eq!(command_state(&BlockState::new("minecraft:stone", &[])).unwrap(), "minecraft:stone");
        for bad in [
            BlockState::new("minecraft:command_block{Command:\"op x\",auto:1b}", &[]),
            BlockState::new("minecraft:stone", &[("a", "b]{Command:\"op x\"}")]),
            BlockState::new("minecraft:stone", &[("a b", "c")]),
            BlockState::new("stone", &[]),
            BlockState::new("Minecraft:Stone", &[]),
        ] {
            assert_eq!(command_state(&bad), None, "{bad:?}");
        }
    }

    #[test]
    fn data_that_runs_commands_is_not_safe() {
        let s = |v: &str| Tag::String(v.into());
        let chest = compound(vec![("id", s("minecraft:chest")), ("Items", Tag::List(vec![]))]);
        assert!(safe_data("minecraft:chest", &chest));
        assert!(!safe_data(
            "minecraft:chest",
            &compound(vec![("id", s("minecraft:command_block")), ("auto", Tag::Byte(1))])
        ));
        // The block decides: data that calls itself a chest still doesn't go to a command block.
        assert!(!safe_data("minecraft:command_block", &chest));
        assert!(!safe_data("minecraft:repeating_command_block", &chest));
        assert!(!safe_data("minecraft:chest", &compound(vec![("id", s("Command_Block"))])), "no namespace, other case");
        // Only blocks on the list get data at all.
        assert!(!safe_data("minecraft:beehive", &chest), "bees are entities of any kind");
        assert!(!safe_data("minecraft:spawner", &chest));
        assert!(safe_data("minecraft:white_shulker_box", &chest));
        assert!(safe_data("minecraft:oak_hanging_sign", &chest));
        // An item in the chest carrying a command block's data.
        let item = compound(vec![
            ("id", s("minecraft:chest")),
            (
                "Items",
                Tag::List(vec![compound(vec![(
                    "components",
                    compound(vec![(
                        "minecraft:block_entity_data",
                        compound(vec![("id", s("minecraft:command_block")), ("auto", Tag::Byte(1))]),
                    )]),
                )])]),
            ),
        ]);
        assert!(!safe_data("minecraft:chest", &item));
        // Text worked out on showing, as JSON and as compound text.
        let selector = compound(vec![("Text1", s(r#"{"selector":"@a"}"#))]);
        assert!(!safe_data("minecraft:oak_sign", &selector));
        // Lenient JSON: keys bare or in single quotes.
        for text in [
            r#"{selector:"@a"}"#,
            r#"{'selector':'@a'}"#,
            r#"{"text":"",extra:[{SCORE:{name:"x",objective:"y"}}]}"#,
            r#"{nbt:"x",'storage':"a:b"}"#,
        ] {
            assert!(!safe_data("minecraft:oak_sign", &compound(vec![("Text1", s(text))])), "{text}");
        }
        let nbt = compound(vec![(
            "front_text",
            compound(vec![("messages", Tag::List(vec![compound(vec![("nbt", s("x")), ("storage", s("a:b"))])]))]),
        )]);
        assert!(!safe_data("minecraft:oak_sign", &nbt));
        // A command block minecart in a spawner.
        let spawner = compound(vec![
            ("id", s("minecraft:spawner")),
            (
                "SpawnData",
                compound(vec![(
                    "entity",
                    compound(vec![("id", s("minecraft:command_block_minecart")), ("Command", s("op x"))]),
                )]),
            ),
        ]);
        assert!(!safe_data("minecraft:spawner", &spawner));
        // A sign whose text runs a command when clicked (old JSON text and the new compound).
        let old = compound(vec![
            ("id", s("minecraft:sign")),
            ("Text1", s(r#"{"text":"","clickEvent":{"action":"run_command","value":"/op x"}}"#)),
        ]);
        assert!(!safe_data("minecraft:oak_sign", &old));
        // Escaped so a plain search wouldn't see it.
        let escaped =
            compound(vec![("Text1", s(r#"{"text":"","clickEvent":{"action":"\u0072un_command","value":"/op x"}}"#))]);
        assert!(!safe_data("minecraft:oak_sign", &escaped));
        let escaped_key = compound(vec![("Text1", s(r#"{"text":"","\u0063lickEvent":{"action":"suggest_command"}}"#))]);
        assert!(!safe_data("minecraft:oak_sign", &escaped_key));
        // Any click event, whatever its action.
        let other = compound(vec![("Text1", s(r#"{"text":"","clickEvent":{"action":"open_url","value":"x"}}"#))]);
        assert!(!safe_data("minecraft:oak_sign", &other));
        let new = compound(vec![
            ("id", s("minecraft:sign")),
            (
                "front_text",
                compound(vec![(
                    "messages",
                    Tag::List(vec![compound(vec![(
                        "click_event",
                        compound(vec![("action", s("run_command")), ("command", s("op x"))]),
                    )])]),
                )]),
            ),
        ]);
        assert!(!safe_data("minecraft:oak_sign", &new));
        let plain = compound(vec![
            ("id", s("minecraft:sign")),
            ("front_text", compound(vec![("messages", Tag::List(vec![s("\"Welcome\"")]))])),
        ]);
        assert!(safe_data("minecraft:oak_sign", &plain));
    }

    #[test]
    fn data_commands_leave_out_where_and_what() {
        let chest = compound(vec![
            ("id", Tag::String("minecraft:chest".into())),
            ("x", Tag::Int(5)),
            ("keepPacked", Tag::Byte(0)),
            ("CustomName", Tag::String("\"Loot\"".into())),
        ]);
        assert_eq!(data_command([10, 64, -2], &chest).unwrap(), r#"data merge block 10 64 -2 {CustomName:"\"Loot\""}"#);
        // Nothing but where and what: nothing to send.
        let empty = compound(vec![("id", Tag::String("minecraft:bed".into())), ("x", Tag::Int(0))]);
        assert_eq!(data_command([0, 0, 0], &empty), None);
        // Too long for a server.
        let huge = compound(vec![("Text", Tag::String("a".repeat(MAX_COMMAND)))]);
        assert_eq!(data_command([0, 0, 0], &huge), None);
    }
}
