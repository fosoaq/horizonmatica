<img src="icon.png" alt="Horizonmatica" width="96" align="right">

# Horizonmatica (a native mod for Horizon)

Litematica for Horizon: schematics (`.litematic`, `.schem`, `.schematic`, `.nbt`) shown as ghost blocks in the
world, the build checked against the schematic, a material list, a **printer** (places the missing blocks itself),
easy place, and selecting an area to save it as a `.litematic`.

The mod is by **keksi2k** ([keksi2k/horizonmatica](https://github.com/keksi2k/horizonmatica), MIT). This is our
copy, maintained here so we don't wait for the original to catch up with every Nightly. It was taken at version
0.3.2 (commit `59af35c`), plus fixes for Nightly 2026-11-13 and the move to the new package format for 2026-11-18
(the former is the same as proposed in [keksi2k/horizonmatica#2](https://github.com/keksi2k/horizonmatica/pull/2) and
[keksi2k/horizon-menus#1](https://github.com/keksi2k/horizon-menus/pull/1)).

The idea, format and behaviour come from [Litematica](https://github.com/maruohon/litematica) (masa, Sakura-Ryoko)
and [Litematica Printer](https://github.com/aleksilassila/litematica-printer) (aleksilassila); none of their code
is in the mod. In game: `/hm credits`.

## Installing

**Mors:** Discover → Mods → Horizonmatica.

**Horizon** (launcher 0.2.110):

1. Mods → **Add from GitHub** → `https://github.com/fosoaq/horizonmatica`.
2. Set the instance's version to **Nightly 2026-12-13** (7ec3f5b) and add version **0.8.1** of the mod: 0.8.2 and
   later are made for Mors' game (Horizon's commit aa3b280, which no Nightly carries) and need Mors. The mod changes
   the game's own code, so it works on exactly the build it was made for; on any other one the launcher leaves it out.
3. **Build**, then play.

The same from the command line:

```sh
horizon-launcher mods add-github https://github.com/fosoaq/horizonmatica --instance NAME --trust-native-code
horizon-launcher install nightly-2026-12-13-7ec3f5b
horizon-launcher prepare --version nightly-2026-12-13-7ec3f5b
horizon-launcher instance version NAME nightly-2026-12-13-7ec3f5b
horizon-launcher native-build --instance NAME --trust-native-code
```

## Usage

Put schematics in the `schematics/` folder next to the instance's `options.txt` (`/hm folder` shows the path),
then `/hm load <name>` or **M**, the mod's menu. Every command, key and menu tab is described in
`docs/README.original.md` and `docs/wiki/` (the original's text).

### Replacing blocks in a schematic

**Materials** tab, **Replace...** button: on the left the schematic's blocks with their counts, on the right every
block of the game (both lists search by English name or id; the first row on the right, Air, removes the block).
Pick a pair and press "Replace X with Y": every such block of the selected placement is replaced. Properties the
new block also has (facing, half, axis, waterlogged...) are kept, the rest take their defaults. Ghosts, the
verifier, the material list, the printer and `/hm paste` use the new schematic at once.

- **Undo** reverts the last replacement, **Reset** all of them. The source file is not changed.
- Unsaved replacements are lost on leaving the world, `/hm reload` and unloading. **Save** writes them to a new
  `.litematic` and the placement becomes that file. Chest contents and sign texts are kept (if the block stays the
  same kind: a sign of any wood, a shulker box of any colour); entities are not.
- Wall variants (`wall_torch`, `oak_wall_sign`) are blocks of their own and are replaced separately.
- As commands: `/hm replace <block> <block>`, `/hm replace undo`, `reset`, `save <name> [overwrite]`;
  `/hm replace` lists the replacements.

### Pasting at once (`/hm paste`)

When there is no need to build it (creative, your own world), the selected placement can be pasted whole:
`/hm paste` or the "Paste into the world" button on the Printer tab (a key can be set on the Keys tab). Blocks are
placed with `/fill` (a run of equal blocks in one command) and `/setblock`, bottom up: full blocks first, then what
hangs on them (torches, doors, plants), then block data: chest contents, sign text (`/data merge`, old schematics
upgraded by Horizon's data fixer).

- Needs command permissions: cheats on in single player, operator on a server. The game mode doesn't matter.
- Only what differs from the schematic is placed; by default the schematic's air leaves the world alone.
  `/hm paste replace` clears the space for the schematic's air too.
- The selected layer (Layers) is respected. Chunks that aren't loaded are skipped: come closer and run
  `/hm paste` again, it delivers what is missing.
- Speed: 64 commands a tick (~1300 a second); `/hm paste speed <n>` (1–1000). A 20×10×20 house takes a second or
  two, a 100×50×100 build tens of seconds.
- `/hm paste status`, `/hm paste cancel`. While pasting, `send_command_feedback` is turned off (otherwise every
  command writes to the chat) and turned back on afterwards.
- Entities (item frames, armor stands, mobs) are not pasted.
- Safety: a schematic is someone else's file, and the commands run with operator rights. So the block state in a
  command comes from the game's registry (not from the file), and block data goes through an allowlist. Only
  chests, barrels, shulker boxes, hoppers, dispensers, droppers, furnaces, brewing stands, shelves, pots, the
  crafter, campfires, lecterns, jukeboxes, signs, banners, heads, beacons, enchanting tables and bells get data,
  and the block actually standing in the cell decides, not what the file says. The rest (command and structure
  blocks, spawners, beehives) are placed without data. Inside the data, `Command`, any click event, computed text
  (the words `selector`, `score`, `nbt`, `interpret` anywhere, in any quotes), any mention of a command or
  structure block (an item carrying their data) and `\u` escapes are cut out. The mod says how many blocks were
  left without data.

The printer's default **Legit** style builds as a person does: the view turns smoothly, the game's own use button is
pressed on what the crosshair is on, the pace varies and it gives way to your mouse. Settings:
[Printer](docs/wiki/Printer.md).

⚠️ The printer and easy place may still break other servers' rules; the *Instant* style and *air place* are easy
for an anticheat to catch. The printer stays off until turned on (`K` or `/hm printer on`).

## Differences from the original

- Mod id `horizonmatica`, the same as the original's: install one of the two, not both. Settings and
  remembered placements are kept under that id, so the original's carry over.
- `menus_game.rs` and `menus/` are a copy of the [horizon-menus](https://github.com/keksi2k/horizon-menus) library
  (the original pulled it in as a submodule and copied it with `vendor_menus.py`); it is now edited right here.

## Building and testing

```sh
cargo test --manifest-path src/core/Cargo.toml    # formats, transforms, verifier, printer
cargo test --manifest-path src/menus/Cargo.toml   # the menu library
```

The mod reaches into the game's internals (block models, placement prediction, the data fixer, the Debug Options
screen for its menu), so it builds **only on the pinned Horizon build** (`[native] horizon` in
`horizon-mod.toml`, a Horizon Nightly). Mors' launcher repins it to its own build, so the same source has to
compile on both: it uses nothing that only Mors' fork has. It is a new-format package (launcher 0.2.70+): the logic is in
support modules of the game (`src/game.rs`, `src/menus_game.rs`, `src/bridge.rs`), the mixin helpers in
`src/mixins/`, and `src/core` and `src/menus` are path crates of the mod's crate; `flate2` is pinned to the game's
version in `Cargo.lock` (`horizon-launcher native-lock .`). The overlay is drawn from
`horizon_mod_render::render::world_drawn` (a replaceable function of the render library), which hands the frame
through the mod's crate to `bridge.rs`.

Build 0b14f8a has no page for the mod's buttons in Options → Mods (the old `settings` hook), so the menu opens
only on the Debug Options screen (F3+F6). The `/hm` subcommand hints in the chat are gone too: the copy of
`chat_tree_for` doesn't compile. The commands themselves work. Settings saved by version 0.4.x were kept in
another format and have to be set again.

## Releasing

Raise `version` in `horizon-mod.toml` and `Cargo.toml`, commit, then tag and push:

```sh
git tag -a vX.Y.Z -m "What changed, in a line or two"
git push origin vX.Y.Z
```

The workflow **Release** runs the tests, packs the `.hmod` (`tools/pack_hmod.py`) and attaches it to a GitHub release;
the tag's message becomes the release notes. Mors' launcher then offers the new version in Discover within a few hours.
