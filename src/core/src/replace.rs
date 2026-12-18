//! Blocks of a loaded schematic replaced by others (as Litematica's schematic editing does, for
//! every block of a kind at once): only the palettes change, the cells stay. The palettes as read
//! are kept, so any replacement can be taken back; saving writes the result as a file of its own.

use crate::bitarray::BitArray;
use crate::nbt::Tag;
use crate::paste::block_entity_data;
use crate::schematic::{BlockState, Region, Schematic};
use std::collections::{BTreeMap, HashMap};

/// What the game's registry knows, as far as replacing needs it.
pub trait Blocks {
    /// The block's default state, with all its properties. None for no such block.
    fn default_state(&self, block: &str) -> Option<BlockState>;
    /// Whether the block has this very state.
    fn has(&self, state: &BlockState) -> bool;
}

/// `old` as the block of `default`: the properties both have keep their value where the new
/// block takes it (facing, half, axis, waterlogged...), the rest is the default's.
pub fn carry(old: &BlockState, default: &BlockState, blocks: &impl Blocks) -> BlockState {
    let mut new = default.clone();
    for (k, v) in &old.properties {
        if new.properties.get(k).is_some_and(|have| have != v) {
            let mut probe = new.clone();
            probe.properties.insert(k.clone(), v.clone());
            if blocks.has(&probe) {
                new = probe;
            }
        }
    }
    new
}

/// The replacements made in one loaded schematic.
#[derive(Clone, Debug)]
pub struct Replacements {
    /// Each region's palette as it was read.
    base: Vec<Vec<BlockState>>,
    /// (block, what it became), in the order they were made.
    rules: Vec<(String, String)>,
}

impl Replacements {
    pub fn new(schematic: &Schematic) -> Self {
        Self { base: schematic.regions.iter().map(|r| r.palette.clone()).collect(), rules: Vec::new() }
    }
    pub fn rules(&self) -> &[(String, String)] {
        &self.rules
    }
    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }
    /// Adds a replacement and gives the palettes with all of them made. `Err` (and nothing
    /// changed) when the game has no block `to`, or `from` is air.
    pub fn push(&mut self, from: &str, to: &str, blocks: &impl Blocks) -> Result<Vec<Vec<BlockState>>, String> {
        let source = BlockState::new(from, &[]);
        if source.is_air() || source.is_void() {
            return Err("empty space can't be replaced".into());
        }
        if from == to {
            return Err("that is the same block".into());
        }
        blocks.default_state(to).ok_or_else(|| format!("no block {to}"))?;
        self.rules.push((from.into(), to.into()));
        Ok(self.palettes(blocks))
    }
    /// Takes the last replacement back. `None` when there is none.
    pub fn undo(&mut self, blocks: &impl Blocks) -> Option<Vec<Vec<BlockState>>> {
        self.rules.pop()?;
        Some(self.palettes(blocks))
    }
    /// Takes all of them back.
    pub fn reset(&mut self) -> Vec<Vec<BlockState>> {
        self.rules.clear();
        self.base.clone()
    }
    fn palettes(&self, blocks: &impl Blocks) -> Vec<Vec<BlockState>> {
        let mut out = self.base.clone();
        for (from, to) in &self.rules {
            let Some(default) = blocks.default_state(to) else { continue };
            for state in out.iter_mut().flatten().filter(|s| s.name == *from) {
                *state = carry(state, &default, blocks);
            }
        }
        out
    }
    /// The schematic to write to a file: palette entries that became the same state merged
    /// (Litematica's palettes hold each state once), and the data of block entities left out
    /// where the block is of another kind now.
    pub fn for_file(&self, schematic: &Schematic) -> Schematic {
        let mut out = schematic.clone();
        for (region, base) in out.regions.iter_mut().zip(&self.base) {
            let keep: Vec<bool> =
                base.iter().zip(&region.palette).map(|(a, b)| entity_kind(&a.name) == entity_kind(&b.name)).collect();
            let mut data = std::mem::take(&mut region.block_entities);
            data.retain(|(p, _)| keep.get(region.palette_index(*p) as usize).copied().unwrap_or(false));
            region.block_entities = data;
            region.merge_palette();
        }
        out
    }
}

/// Blocks with the same kind hold the same block entity: a sign of any wood, a shulker box of
/// any colour. Anything else only itself.
fn entity_kind(block: &str) -> &str {
    for (end, kind) in [
        ("_hanging_sign", "hanging_sign"),
        ("_sign", "sign"),
        ("shulker_box", "shulker_box"),
        ("_banner", "banner"),
        ("_bed", "bed"),
    ] {
        if block.ends_with(end) {
            return kind;
        }
    }
    block
}

/// How many cells each block of the schematic takes, most first. Air and structure void are
/// left out. `histograms`: each region's cells per palette entry.
pub fn block_counts(schematic: &Schematic, histograms: &[Vec<u64>]) -> Vec<(String, u64)> {
    let mut counts: BTreeMap<&str, u64> = BTreeMap::new();
    for (region, histogram) in schematic.regions.iter().zip(histograms) {
        for (state, &n) in region.palette.iter().zip(histogram) {
            if n > 0 && !state.is_air() && !state.is_void() {
                *counts.entry(&state.name).or_insert(0) += n;
            }
        }
    }
    let mut list: Vec<(String, u64)> = counts.into_iter().map(|(b, n)| (b.to_string(), n)).collect();
    list.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    list
}

/// A block entity as a `.litematic` holds it: its own data with the cell in `x`, `y`, `z`.
pub(crate) fn tile_entity(p: [i32; 3], tag: &Tag) -> Option<Tag> {
    let Tag::Compound(mut map) = block_entity_data(tag)? else { return None };
    for (k, v) in ["x", "y", "z"].into_iter().zip(p) {
        map.insert(k.into(), Tag::Int(v));
    }
    Some(Tag::Compound(map))
}

impl Region {
    /// Makes every palette entry unique, with air (of any kind) as entry 0; the cells follow.
    fn merge_palette(&mut self) {
        let mut palette = vec![BlockState::air()];
        let mut index: HashMap<BlockState, u32> = HashMap::new();
        let map: Vec<u32> = self
            .palette
            .iter()
            .map(|s| {
                if s.is_air() {
                    return 0;
                }
                *index.entry(s.clone()).or_insert_with(|| {
                    palette.push(s.clone());
                    palette.len() as u32 - 1
                })
            })
            .collect();
        if map.iter().enumerate().all(|(i, &m)| i as u32 == m) {
            return;
        }
        let volume = self.volume();
        let mut blocks = BitArray::new(BitArray::bits_for(palette.len()), volume);
        for i in 0..volume {
            let was = self.cell(i);
            let now = map.get(was as usize).or(map.first()).copied().unwrap_or(0);
            if now != 0 {
                blocks.set(i, now);
            }
        }
        self.palette = palette;
        self.set_cells(blocks);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schematic::Metadata;

    /// Stairs have facing and half; a log an axis; planks and air nothing; a wall its own sides.
    struct Game;
    impl Blocks for Game {
        fn default_state(&self, block: &str) -> Option<BlockState> {
            let props: &[(&str, &str)] = match block {
                b if b.ends_with("_stairs") => &[("facing", "north"), ("half", "bottom")],
                b if b.ends_with("_log") => &[("axis", "y")],
                b if b.ends_with("_wall") => &[("north", "none")],
                b if b.ends_with("_sign") => &[("rotation", "0")],
                "minecraft:chest" | "minecraft:furnace" => &[("facing", "north")],
                b if b.ends_with("_planks") || b == "minecraft:air" || b == "minecraft:barrel" => &[],
                _ => return None,
            };
            Some(BlockState::new(block, props))
        }
        fn has(&self, s: &BlockState) -> bool {
            let ok = |k: &str, v: &str| match k {
                "facing" => ["north", "south", "east", "west"].contains(&v),
                "half" => ["top", "bottom"].contains(&v),
                "axis" => ["x", "y", "z"].contains(&v),
                "north" => ["none", "low", "tall"].contains(&v),
                "rotation" => v.parse::<u8>().is_ok_and(|n| n < 16),
                _ => false,
            };
            s.properties.iter().all(|(k, v)| ok(k, v))
        }
    }

    fn sample() -> Schematic {
        let mut region = Region::from_fn("r", [0; 3], [4, 1, 1], |[x, ..]| match x {
            0 => BlockState::new("minecraft:oak_stairs", &[("facing", "east"), ("half", "top")]),
            1 => BlockState::new("minecraft:oak_planks", &[]),
            2 => BlockState::new("minecraft:spruce_planks", &[]),
            _ => BlockState::new("minecraft:oak_sign", &[("rotation", "3")]),
        });
        let text = Tag::Compound(
            [("id".to_string(), Tag::String("minecraft:sign".into())), ("text".to_string(), Tag::Int(7))].into(),
        );
        region.block_entities.push(([3, 0, 0], text));
        Schematic { version: 7, data_version: 4000, metadata: Metadata::default(), regions: vec![region] }
    }

    fn apply(s: &mut Schematic, palettes: Vec<Vec<BlockState>>) {
        for (r, p) in s.regions.iter_mut().zip(palettes) {
            r.palette = p;
        }
    }

    #[test]
    fn states_keep_what_the_new_block_takes() {
        let stairs = BlockState::new("minecraft:oak_stairs", &[("facing", "east"), ("half", "top")]);
        let to = |b: &str, s: &BlockState| carry(s, &Game.default_state(b).unwrap(), &Game).to_string_full();
        assert_eq!(to("minecraft:spruce_stairs", &stairs), "minecraft:spruce_stairs[facing=east,half=top]");
        assert_eq!(to("minecraft:oak_planks", &stairs), "minecraft:oak_planks");
        assert_eq!(to("minecraft:furnace", &stairs), "minecraft:furnace[facing=east]");
        // A fence's `north=true` is no value of a wall's.
        let fence = BlockState::new("minecraft:oak_fence", &[("north", "true")]);
        assert_eq!(to("minecraft:stone_wall", &fence), "minecraft:stone_wall[north=none]");
    }

    #[test]
    fn replaced_and_taken_back() {
        let mut s = sample();
        let original = s.clone();
        let mut r = Replacements::new(&s);
        let p = r.push("minecraft:oak_stairs", "minecraft:spruce_stairs", &Game).unwrap();
        apply(&mut s, p);
        assert_eq!(s.regions[0].state([0, 0, 0]).to_string_full(), "minecraft:spruce_stairs[facing=east,half=top]");
        assert_eq!(s.regions[0].state([1, 0, 0]).name, "minecraft:oak_planks");
        // A second one works on the result of the first.
        let p = r.push("minecraft:spruce_stairs", "minecraft:oak_planks", &Game).unwrap();
        apply(&mut s, p);
        assert_eq!(s.regions[0].state([0, 0, 0]).name, "minecraft:oak_planks");
        assert_eq!(block_counts(&s, &[s.regions[0].histogram()])[0], ("minecraft:oak_planks".to_string(), 2));
        let p = r.undo(&Game).unwrap();
        apply(&mut s, p);
        assert_eq!(s.regions[0].state([0, 0, 0]).name, "minecraft:spruce_stairs");
        let p = r.reset();
        apply(&mut s, p);
        assert_eq!(s, original);
        assert!(r.undo(&Game).is_none() && r.is_empty());
    }

    #[test]
    fn refused() {
        let mut r = Replacements::new(&sample());
        assert!(r.push("minecraft:air", "minecraft:oak_planks", &Game).is_err());
        assert!(r.push("minecraft:structure_void", "minecraft:oak_planks", &Game).is_err());
        assert!(r.push("minecraft:oak_planks", "minecraft:oak_planks", &Game).is_err());
        assert!(r.push("minecraft:oak_planks", "minecraft:nonsense", &Game).is_err());
        assert!(r.is_empty());
    }

    #[test]
    fn file_holds_each_state_once_and_keeps_the_cells() {
        let mut s = sample();
        let mut r = Replacements::new(&s);
        r.push("minecraft:oak_planks", "minecraft:spruce_planks", &Game).unwrap();
        r.push("minecraft:oak_stairs", "minecraft:air", &Game).unwrap();
        let p = r.push("minecraft:oak_sign", "minecraft:birch_sign", &Game).unwrap();
        apply(&mut s, p);
        let back = Schematic::from_bytes(&r.for_file(&s).to_bytes()).unwrap();
        let region = &back.regions[0];
        assert_eq!(region.palette.len(), 3, "{:?}", region.palette);
        assert!(region.state([0, 0, 0]).is_air());
        assert_eq!(region.state([1, 0, 0]).name, "minecraft:spruce_planks");
        assert_eq!(region.state([2, 0, 0]).name, "minecraft:spruce_planks");
        assert_eq!(region.state([3, 0, 0]).to_string_full(), "minecraft:birch_sign[rotation=3]");
        // The sign's text went along, at its cell.
        assert_eq!(region.block_entities.len(), 1);
        let (at, tag) = &region.block_entities[0];
        assert_eq!((*at, tag.get("text").and_then(Tag::int)), ([3, 0, 0], Some(7)));
        assert_eq!(tag.get("id").and_then(Tag::str), Some("minecraft:sign"));
    }

    #[test]
    fn another_kind_of_block_loses_its_data() {
        let mut s = sample();
        let mut r = Replacements::new(&s);
        let p = r.push("minecraft:oak_sign", "minecraft:barrel", &Game).unwrap();
        apply(&mut s, p);
        assert!(r.for_file(&s).regions[0].block_entities.is_empty());
        // Only in the file: taken back, the sign still has its text.
        let p = r.reset();
        apply(&mut s, p);
        assert_eq!(r.for_file(&s), s);
        assert_eq!(s.regions[0].block_entities.len(), 1);
    }
}
