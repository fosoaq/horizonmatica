<img src="icon.png" alt="Horizonmatica icon" width="96" align="right">

# Horizonmatica with extras

A fork of [keksi2k/horizonmatica](https://github.com/keksi2k/horizonmatica) (MIT): the same mod, with the extras
below on top. Everything in the original's [README](README.md) and [wiki](docs/wiki/Home.md) holds here too.

- **Based on** Horizonmatica 0.5.6. Releases here count on from 0.10.0.
- **Same mod id** (`horizonmatica`): install this one or the original, not both. Settings and remembered placements
  carry over either way, also from the original's 0.3 and from earlier builds of this fork.
- **Languages:** English, French, German and Spanish, as the original, and Russian.

## What is added

### A printer that builds like a player (the default)

The printer has two styles (Printer tab, or `/hm printer style legit|instant`):

- **Legit** (the default) builds as a person does. The view turns to each block the way a hand turns it: it starts
  and ends slowly, bows a little and moves in whole mouse steps. Then the game's own use button is pressed on what
  the crosshair is on. The pace varies, with a longer rest now and then. It gives way to your mouse and keys, waits
  while you walk, crouches at edges and builds in rows around where you look; blocks behind you wait until you turn
  to them.
- **Instant** is the printer as the original has it: each click carries its own look for one tick, the camera never
  moves.

With the **hidden** look (`/hm printer look hidden`) only what the server sees turns, the camera stays: others see
your head turn. It works while you stand still.

Everything is a setting on the Printer tab and on the mod's page in Options › Mods: the pace and how much it varies,
the turn speed, how wide around your view it builds, the delays for a slot change and for a stack fetched from the
inventory, the rests, the pause after your own input, crouching (never, at edges, always), the order (in rows,
nearest first) and building while you walk. Two presets set them at once: `/hm printer preset calm|brisk`.

The printer also takes blocks from the **whole inventory**, not only the hotbar (as the game's pick block swaps a
stack in): `/hm printer inventory on|off`, on by default.

⚠️ The printer and easy place may still break other servers' rules. The Instant style and *air place* are easy for
an anticheat to catch. The printer stays off until you turn it on (`K` or `/hm printer on`).

### Pasting at once (`/hm paste`)

When there is no need to build it (creative, a world of your own), the selected placement is pasted whole:
`/hm paste`, or *Paste into the world* on the Printer tab (a key can be set in Options › Controls). Blocks go in
with `/fill` (a run of equal blocks in one command) and `/setblock`, bottom up: full blocks first, then what hangs
on them (torches, doors, plants), then the block entities' data: chest contents and sign texts (`/data merge`).

- It needs the rights for commands: cheats on in single player, an operator on a server.
- Only what differs from the schematic is set; the schematic's air leaves the world alone, unless
  `/hm paste replace` (which clears the space too).
- The layers shown are respected. Chunks that aren't loaded are skipped: come closer and paste again.
- 64 commands a tick unless set: `/hm paste speed <1–1000>`. `/hm paste status`, `/hm paste cancel`. The command
  feedback is off while it runs and on again afterwards.
- Entities (item frames, armor stands, mobs) aren't pasted.
- Safety: a schematic is someone else's file, and the commands run with an operator's rights. A block state in a
  command is the game's own, not the file's text, and block data goes through an allowlist: only containers,
  signs, banners, heads and a few more get data, by the block actually standing there; command blocks, spawners and
  the like get none, and anything in the data that could run a command (click events, computed text, command
  block items, `\u` escapes) is cut out. The mod says how many blocks were left without data.

### Replacing blocks in a schematic

Materials tab, *Replace...*: the schematic's blocks with their counts on the left, every block of the game on the
right (both search by name or id; *Air* removes the block). Pick a pair and replace: every such block of the
selected placement becomes the other one. Properties both blocks have (facing, half, axis, waterlogged...) are kept,
the rest take their defaults. The ghosts, the verifier, the material list, the printer and the paste use the new
schematic at once.

- *Undo* takes the last replacement back, *Reset* all of them. The source file isn't changed.
- *Save* writes the result as a new `.litematic`, and the placement becomes that file. Chest contents and sign
  texts are kept where the block stays of the same kind (a sign of any wood, a shulker box of any colour); entities
  are not.
- As commands: `/hm replace <block> <block>`, `/hm replace undo`, `reset`, `save <name> [overwrite]`;
  `/hm replace` lists the replacements.

### Dig mode and the blocks to break

- **Dig mode** (`/hm dig`, or Display): only the extra blocks show, the ones the world has where the schematic wants
  air, marked pink through everything and however far. Missing and wrong blocks are left out until it is off. Made
  for building underground: pick a layer, dig what is pink, switch it off to see what to place.
- **Highlight extra blocks** (`/hm highlight extra`, and *Extra* beside *Missing* and *Wrong* in the Materials tab)
  marks the blocks to break without hiding the rest.

### The material list of the layers shown

With some layers shown, the material list (in the menu and in the HUD) counts only those layers. The Materials tab
has the layer buttons and says which layers the list is for.

### The overlay follows the camera

The overlay and the highlights are built around where the view is, not around the player: with a free camera far
from the body, the schematic shows its real blocks there.

## Installing

Horizon's launcher: Mods › **Add from GitHub** › `https://github.com/fosoaq/horizonmatica`, then Build.

The mod changes the game's own code, so it builds only on the exact Horizon build its manifest names
(`[native] horizon` in `hmod/horizon-mod.toml`). The current release is made for Horizon `aa3b280`, the last commit
for Minecraft 26.3, which no Nightly carries; on a Horizon Nightly, take the original from the launcher's mod list
until a release here follows Minecraft 26.4.1.

## Building and testing

```sh
cargo test -p horizonmatica-core     # formats, transforms, verifier, printer, paste, replace, the legit hand
python3 tools/check_lang.py          # every language has every text
python3 tools/pack_hmod.py           # dist/horizonmatica-<version>.hmod
```

A release is a tag `vX.Y.Z` equal to the version in `hmod/horizon-mod.toml` (`git tag -a vX.Y.Z -m "notes"`):
the workflow *Release* runs the tests, packs the `.hmod` and attaches it to a GitHub release, with the tag's message
as its notes.

Each release's `.hmod` carries GitHub's build provenance: `gh attestation verify horizonmatica-X.Y.Z.hmod -R
fosoaq/horizonmatica` shows it was built by this repository's workflow from the tagged commit. (`minisign.pub` is
the original's key, for the original's releases.)

## Keeping up with the original

`main` takes the original's releases in by merging them (never rebasing), so its history stays the original's with
the extras on top. The extras live in files of their own where they can (`hmod/src/legit.rs`, `paste.rs`,
`replace.rs`, `hmod/src/core/src/human.rs`, `paste.rs`, `replace.rs`); in the original's files they are small hooks.
The texts they add stand in one block at the top of each language file.
