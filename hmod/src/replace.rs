//! Blocks of the selected placement replaced by others, every block of a kind at once (as
//! Litematica's schematic editing does): `/hm replace <block> <block>`, undo, reset, and saving the
//! result as a `.litematic` of its own, which the placement then is. The source file isn't changed.
//! The menu's way to it is the Materials tab's Replace view (`view`).

use crate::i18n::item_name;
use crate::runtime::{self, display_name, State};
use crate::store;
use crate::ui::{Rect, Ui};
use crate::world::World;
use horizonmatica_core::replace::{self as edit, Replacements};
use horizonmatica_core::BlockState;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::mpsc::Receiver;
use std::sync::Arc;

/// The replacements of each loaded placement (by its slot id), and the Replace view's state.
#[derive(Default)]
struct Kept {
    made: HashMap<u64, Replacements>,
    /// A replaced schematic being written: the slot, the file, its name, and the thread's answer.
    writing: Option<(u64, String, String, Receiver<Result<(), String>>)>,
    /// The Replace view is open in the Materials tab.
    open: bool,
    /// The placement the view was last drawn for, and what is picked in its two lists.
    slot: u64,
    from: Option<String>,
    to: Option<String>,
    /// The file a save would overwrite, once asked.
    overwrite: Option<String>,
    /// Every block of the game: name, item (for the icon; empty for none), label.
    all: Option<Arc<Vec<(String, String, String)>>>,
}

thread_local! {
    static KEPT: RefCell<Kept> = RefCell::new(Kept::default());
}

fn kept<R>(f: impl FnOnce(&mut Kept) -> R) -> R {
    KEPT.with_borrow_mut(f)
}

/// The game's blocks, as replacing needs them.
struct GameBlocks<'a, 'w>(&'a World<'w>);

impl edit::Blocks for GameBlocks<'_, '_> {
    fn default_state(&self, block: &str) -> Option<BlockState> {
        let id = self.0.host.block_state_id(block)?;
        self.0.host.block_state_string(id).and_then(|t| BlockState::parse(&t))
    }
    fn has(&self, state: &BlockState) -> bool {
        self.0.host.block_state_id(&state.to_string_full()).is_some()
    }
}

/// A block's full name as typed or picked: `oak_planks`, `minecraft:oak_planks`.
fn block_name(text: &str) -> Result<String, String> {
    BlockState::parse(text).map(|b| b.name).ok_or_else(|| tr!("err.not_a_block", text))
}

/// Each region's cells per palette entry.
fn histograms(s: &State, slot: usize) -> Vec<Vec<u64>> {
    s.slots[slot].placement.schematic.regions.iter().map(|r| r.histogram()).collect()
}

/// The selected placement's index, to replace in it: not while it is pasted or being written.
fn replace_slot(s: &State) -> Result<usize, String> {
    let slot = s.sel().ok_or_else(|| tr!("err.no_schematic"))?;
    if crate::paste::busy_with(slot.id) {
        return Err(tr!("err.replace_pasting"));
    }
    if let Some(file) = kept(|k| k.writing.as_ref().filter(|w| w.0 == slot.id).map(|w| w.1.clone())) {
        return Err(tr!("err.still_saving", file));
    }
    Ok(s.selected)
}

/// The selected placement with other palettes: counted again, and whatever was built from the old
/// ones is stale.
fn set_palettes(w: &World<'_>, s: &mut State, i: usize, palettes: Vec<Vec<BlockState>>) {
    s.slots[i].placement.set_palettes(palettes);
    let histograms = histograms(s, i);
    let mut slot = s.slots.remove(i);
    slot.totals = runtime::count_totals(w, s, &slot.placement, &histograms);
    s.slots.insert(i, slot);
    runtime::reset_caches(s);
}

/// `/hm replace ...`.
pub fn command(w: &World<'_>, rest: &[&str]) -> Result<Vec<String>, String> {
    match rest {
        [] => Ok(lines()),
        ["undo"] => Ok(vec![undo(w, false)?]),
        ["reset"] => Ok(vec![undo(w, true)?]),
        ["save", name @ ..] if !name.is_empty() => {
            let overwrite = name.last() == Some(&"overwrite") && name.len() > 1;
            let name = name[..name.len() - usize::from(overwrite)].join(" ");
            Ok(vec![save(w, &name, overwrite)?])
        }
        [from, to] => Ok(vec![replace(w, from, to)?]),
        _ => Err(tr!("err.usage_replace")),
    }
}

/// Every block `from` of the selected placement becomes `to`.
fn replace(w: &World<'_>, from: &str, to: &str) -> Result<String, String> {
    let (from, to) = (block_name(from)?, block_name(to)?);
    if from == to {
        return Err(tr!("err.replace_same"));
    }
    if BlockState::new(&from, &[]).is_air() {
        return Err(tr!("err.replace_air"));
    }
    if w.host.block_state_id(&to).is_none() {
        return Err(tr!("err.not_a_block", to));
    }
    let blocks = GameBlocks(w);
    runtime::with(|s| {
        let i = replace_slot(s)?;
        let cells = edit::block_counts(&s.slots[i].placement.schematic, &histograms(s, i))
            .into_iter()
            .find(|(b, _)| *b == from)
            .map(|(_, n)| n)
            .ok_or_else(|| tr!("err.replace_none", item_name(&from)))?;
        let id = s.slots[i].id;
        let schematic = &s.slots[i].placement.schematic;
        let palettes = kept(|k| k.made.entry(id).or_insert_with(|| Replacements::new(schematic)).push(&from, &to, &blocks))?;
        set_palettes(w, s, i, palettes);
        Ok(tr!("chat.replaced", item_name(&from), item_name(&to), cells))
    })
}

/// Takes back the last replacement in the selected placement, or all of them.
fn undo(w: &World<'_>, all: bool) -> Result<String, String> {
    let blocks = GameBlocks(w);
    runtime::with(|s| {
        let i = replace_slot(s)?;
        let id = s.slots[i].id;
        let (last, palettes) = kept(|k| {
            let made = k.made.get_mut(&id)?;
            let last = made.rules().last().cloned()?;
            let palettes = if all { made.reset() } else { made.undo(&blocks)? };
            Some((last, palettes))
        })
        .ok_or_else(|| tr!("err.replace_nothing"))?;
        set_palettes(w, s, i, palettes);
        Ok(if all { tr!("chat.replace_reset") } else { tr!("chat.replace_undone", item_name(&last.0), item_name(&last.1)) })
    })
}

/// The replacements of the selected placement, for `/hm replace`.
fn lines() -> Vec<String> {
    runtime::with(|s| match s.sel() {
        Some(slot) => {
            let rules = kept(|k| k.made.get(&slot.id).map(|r| r.rules().to_vec()).unwrap_or_default());
            if rules.is_empty() {
                vec![tr!("chat.replace_none")]
            } else {
                rules.iter().map(|(a, b)| tr!("chat.replace_rule", item_name(a), item_name(b))).collect()
            }
        }
        None => vec![tr!("err.no_schematic")],
    })
}

/// Saves the selected placement's schematic, its replaced blocks in it, as `<name>.litematic`; once
/// written, the placement is that file.
fn save(w: &World<'_>, name: &str, overwrite: bool) -> Result<String, String> {
    let stem = runtime::file_stem(name)?;
    let file = format!("{stem}.litematic");
    let path = store::schematics_dir(w)?.join(&file);
    if path.exists() && !overwrite {
        return Err(tr!("err.replace_exists", file, name));
    }
    if kept(|k| k.writing.is_some()) {
        return Err(tr!("err.replace_writing"));
    }
    let author = w.player.and_then(|p| p.name(w.host)).unwrap_or_default();
    let (id, made, mut schematic) = runtime::with(|s| {
        let i = replace_slot(s)?;
        let id = s.slots[i].id;
        let made = kept(|k| k.made.get(&id).filter(|m| !m.is_empty()).cloned()).ok_or_else(|| tr!("err.replace_nothing"))?;
        Ok::<_, String>((id, made, s.slots[i].placement.schematic.clone()))
    })?;
    let entities: usize = schematic.regions.iter().map(|r| r.entity_count).sum();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
    let (lo, hi) = schematic.bounds();
    let m = &mut schematic.metadata;
    m.name = name.trim().to_string();
    m.time_modified = now;
    if m.time_created == 0 {
        m.time_created = now;
    }
    if m.author.is_empty() {
        m.author = author;
    }
    m.enclosing_size = [0, 1, 2].map(|i| hi[i] - lo[i] + 1);
    m.region_count = schematic.regions.len() as i64;
    m.total_volume = schematic.regions.iter().map(|r| r.volume() as i64).sum();
    let given = schematic.metadata.name.clone();
    let (tx, rx) = std::sync::mpsc::channel();
    let tmp_name = format!("{file}.tmp");
    std::thread::spawn(move || {
        let mut out = made.for_file(&schematic);
        drop(schematic);
        out.metadata.total_blocks = out.block_count() as i64;
        let tmp = path.with_file_name(tmp_name);
        let written = std::fs::write(&tmp, out.to_bytes()).map_err(|e| format!("{}: {e}", tmp.display())).and_then(|()| {
            std::fs::rename(&tmp, &path).map_err(|e| {
                let _ = std::fs::remove_file(&tmp);
                format!("{}: {e}", path.display())
            })
        });
        let _ = tx.send(written);
    });
    let line = if entities > 0 { tr!("chat.replace_saving_entities", file, entities) } else { tr!("chat.replace_saving", file) };
    kept(|k| k.writing = Some((id, file, given, rx)));
    Ok(line)
}

/// Each tick: a written file makes its placement that file.
pub fn step(w: &World<'_>) {
    let Some(result) = kept(|k| k.writing.as_ref().and_then(|wr| wr.3.try_recv().ok())) else { return };
    let Some((id, file, given, _)) = kept(|k| k.writing.take()) else { return };
    let line = match result {
        Ok(()) => {
            runtime::with(|s| {
                if let Some(slot) = s.slots.iter_mut().find(|x| x.id == id) {
                    slot.placement.file_name = file.clone();
                    slot.placement.schematic.metadata.name = given;
                    // The file holds the replaced blocks: they are what it has now.
                    let base = Replacements::new(&slot.placement.schematic);
                    kept(|k| k.made.insert(id, base));
                }
            });
            runtime::save_placements(w);
            tr!("chat.replace_saved", file)
        }
        Err(e) => tr!("error", tr!("err.write", file, e)),
    };
    runtime::with(|s| s.message = line.clone());
    runtime::say(&line);
}

// ---------------------------------------------------------------- the Materials tab's Replace view

/// Whether the Materials tab shows the Replace view.
pub fn open() -> bool {
    kept(|k| k.open)
}

pub fn set_open(open: bool) {
    kept(|k| k.open = open);
}

/// Runs a command for the screen; its first line (or the error) shows at the bottom.
fn act(w: &World<'_>, args: &[&str]) {
    let msg = match runtime::run(w, args) {
        Ok(lines) => lines.into_iter().next().unwrap_or_default(),
        Err(e) => tr!("error", e),
    };
    runtime::with(|s| s.message = msg);
}

/// Every block of the game but air and structure void, in the registry's order.
fn all_blocks(w: &World<'_>) -> Arc<Vec<(String, String, String)>> {
    if let Some(list) = kept(|k| k.all.clone()) {
        return list;
    }
    let mut list = Vec::new();
    for key in w.host.block_keys() {
        // The block's name, from its default state's text.
        let Some(state) = w.host.block_state_default(key).and_then(|s| w.host.block_state_string(s)).and_then(|t| BlockState::parse(&t)) else {
            continue;
        };
        let state = BlockState::new(&state.name, &[]);
        if state.is_air() || state.is_void() {
            continue;
        }
        let item = w.host.block_item(key).map(|i| i.id(w.host)).filter(|i| !i.is_empty() && i != "minecraft:air").unwrap_or_default();
        list.push((state.name.clone(), item, item_name(&state.name)));
    }
    let list = Arc::new(list);
    // Empty before the game's block table is complete: asked again next time.
    if !list.is_empty() {
        kept(|k| k.all = Some(list.clone()));
    }
    list
}

/// The item a block's icon shows; empty for none.
fn block_item(w: &World<'_>, block: &str) -> String {
    w.host
        .block_state_id(block)
        .and_then(|id| w.host.block_item(id.block()))
        .map(|i| i.id(w.host))
        .filter(|i| !i.is_empty() && i != "minecraft:air")
        .unwrap_or_default()
}

/// A list of blocks to pick one from: (name, item, label, text on the right). The one clicked.
fn block_rows(ui: &mut Ui<'_>, id: &str, area: Rect, rows: &[(&str, &str, &str, String)], picked: Option<&str>) -> Option<String> {
    ui.fill(area, 0x9000_0000);
    ui.frame(area, 0xFF50_5050);
    let row_h = 18.0;
    let content = rows.len() as f32 * row_h + 4.0;
    let y0 = ui.scroll_begin(id, area, content);
    let mut clicked = None;
    for (i, (name, item, label, right)) in rows.iter().enumerate() {
        let y = y0 + 2.0 + i as f32 * row_h;
        if y + row_h < area[1] || y > area[1] + area[3] {
            continue;
        }
        let row = [area[0] + 2.0, y, area[2] - 10.0, row_h];
        if picked == Some(*name) {
            ui.fill(row, 0x5055_FFFF);
        } else if ui.hovered(row) {
            ui.fill(row, 0x25FF_FFFF);
        }
        if ui.hovered(row) {
            ui.tooltip(&[label, name]);
        }
        if !item.is_empty() {
            ui.item(row[0] + 1.0, y + 1.0, item, 16.0);
        }
        let rw = ui.text_width(right);
        ui.text_fit(row[0] + 20.0, y + 5.0, row[2] - rw - 28.0, label, 0xE0E0E0);
        ui.text_right(row[0] + row[2] - 2.0, y + 5.0, right, 0xA0A0A0);
        if ui.clicked(row) {
            clicked = Some(name.to_string());
        }
    }
    ui.scroll_end(id, area, content);
    clicked
}

/// The Replace view: the schematic's blocks on the left, every block of the game on the right,
/// what was replaced, and saving the result.
pub fn view(w: &World<'_>, ui: &mut Ui<'_>, r: Rect) {
    let back = crate::tr!("menu.rep.back");
    let back_w = (ui.text_width(&back) + 16.0).max(44.0);
    if ui.button([r[0], r[1], back_w, 20.0], &back, true) {
        set_open(false);
        return;
    }
    let Some((slot_id, name, mine)) = runtime::with(|s| {
        let slot = s.sel()?;
        let mine = edit::block_counts(&slot.placement.schematic, &histograms(s, s.selected));
        Some((slot.id, display_name(&slot.placement), mine))
    }) else {
        ui.text(r[0] + back_w + 8.0, r[1] + 6.0, &tr!("err.no_schematic"), 0xA0A0A0);
        return;
    };
    let rules = kept(|k| k.made.get(&slot_id).map(|m| m.rules().to_vec()).unwrap_or_default());
    // Another placement: its own name to save under, nothing picked.
    if kept(|k| std::mem::replace(&mut k.slot, slot_id)) != slot_id {
        ui.set_edit("replace_name", &tr!("menu.rep.edited", name));
        kept(|k| {
            k.from = None;
            k.overwrite = None;
        });
    }
    let (from, to) = kept(|k| (k.from.clone(), k.to.clone()));
    let from = from.filter(|f| mine.iter().any(|(b, _)| b == f));
    let right = r[0] + r[2];
    let undo_label = tr!("menu.rep.undo");
    let reset_label = tr!("menu.rep.reset");
    let undo_w = (ui.text_width(&undo_label) + 16.0).max(50.0);
    let reset_w = (ui.text_width(&reset_label) + 16.0).max(50.0);
    let mut tip: Vec<String> = vec![tr!("menu.rep.undo_tip")];
    tip.extend(rules.iter().rev().take(8).map(|(a, b)| tr!("chat.replace_rule", item_name(a), item_name(b))));
    let tip: Vec<&str> = tip.iter().map(String::as_str).collect();
    let text = match rules.len() {
        0 => tr!("menu.rep.pick"),
        n => tr!("menu.rep.count", n),
    };
    let tx = r[0] + back_w + 8.0;
    ui.text_fit(tx, r[1] + 6.0, right - undo_w - reset_w - 12.0 - tx, &text, if rules.is_empty() { 0xE0E0E0 } else { 0xFFFF55 });
    if ui.button_tip([right - undo_w - reset_w - 4.0, r[1], undo_w, 20.0], &undo_label, !rules.is_empty(), &tip) {
        act(w, &["replace", "undo"]);
    }
    if ui.button_tip([right - reset_w, r[1], reset_w, 20.0], &reset_label, !rules.is_empty(), &[&tr!("menu.rep.reset_tip")]) {
        act(w, &["replace", "reset"]);
    }

    let half = ((r[2] - 6.0) / 2.0).floor();
    let top = r[1] + 24.0;
    let (ly, lh) = (top + 22.0, r[3] - 24.0 - 22.0 - 50.0);
    // Left: what is in the schematic.
    let query = ui.edit("replace_mine", [r[0] + 1.0, top, half - 2.0, 18.0], &tr!("menu.rep.in_schematic"), 64).to_lowercase();
    let labels: Vec<(String, String)> = mine.iter().map(|(b, _)| (block_item(w, b), item_name(b))).collect();
    let rows: Vec<(&str, &str, &str, String)> = mine
        .iter()
        .zip(&labels)
        .filter(|((b, _), (_, label))| b.contains(&query) || label.to_lowercase().contains(&query))
        .map(|((b, n), (item, label))| (b.as_str(), item.as_str(), label.as_str(), n.to_string()))
        .collect();
    if let Some(b) = block_rows(ui, "replace_from", [r[0], ly, half, lh], &rows, from.as_deref()) {
        kept(|k| k.from = Some(b));
    }
    // Right: every block, and nothing at all.
    let rx = r[0] + half + 6.0;
    let rw = r[2] - half - 6.0;
    let query = ui.edit("replace_all", [rx + 1.0, top, rw - 2.0, 18.0], &tr!("menu.rep.with"), 64).to_lowercase();
    let all = all_blocks(w);
    let air = tr!("menu.rep.air");
    let mut rows: Vec<(&str, &str, &str, String)> = Vec::new();
    if air.to_lowercase().contains(&query) || "minecraft:air".contains(&query) {
        rows.push(("minecraft:air", "", air.as_str(), String::new()));
    }
    rows.extend(
        all.iter()
            .filter(|(b, _, label)| b.contains(&query) || label.to_lowercase().contains(&query))
            .map(|(b, item, label)| (b.as_str(), item.as_str(), label.as_str(), String::new())),
    );
    if let Some(b) = block_rows(ui, "replace_to", [rx, ly, rw, lh], &rows, to.as_deref()) {
        kept(|k| k.to = Some(b));
    }

    let by = r[1] + r[3] - 46.0;
    let label = match (&from, &to) {
        (Some(a), Some(b)) => tr!("menu.rep.replace_with", item_name(a), item_name(b)),
        _ => tr!("menu.rep.replace"),
    };
    let label = ui.fit(&label, r[2] - 10.0);
    let ready = from.is_some() && to.is_some() && from != to;
    if ui.button_tip([r[0], by, r[2], 20.0], &label, ready, &[&tr!("menu.rep.replace_tip")])
        && let (Some(a), Some(b)) = (&from, &to)
    {
        act(w, &["replace", a, b]);
        kept(|k| k.from = None);
    }
    let sy = by + 24.0;
    let save_as = tr!("menu.rep.save_as");
    let label_w = ui.text_width(&save_as) + 6.0;
    ui.text(r[0], sy + 6.0, &save_as, 0xFFFFFF);
    let typed = ui.edit("replace_name", [r[0] + label_w, sy + 1.0, r[2] - label_w - 86.0, 18.0], &tr!("menu.rep.name_hint"), 80);
    let stem = runtime::file_stem(&typed);
    let exists = stem.as_ref().is_ok_and(|s| store::schematics_dir(w).is_ok_and(|d| d.join(format!("{s}.litematic")).exists()));
    let confirm = kept(|k| k.overwrite.clone()).is_some_and(|n| stem.as_ref().is_ok_and(|s| *s == n));
    let busy = kept(|k| k.writing.is_some());
    let tip = [tr!("menu.rep.save_tip_1"), tr!("menu.rep.save_tip_2")];
    let tip: Vec<&str> = tip.iter().map(String::as_str).collect();
    let label = if exists && confirm { tr!("menu.save.overwrite") } else { tr!("menu.save.save") };
    if ui.button_tip([right - 82.0, sy, 82.0, 20.0], &label, stem.is_ok() && !rules.is_empty() && !busy, &tip)
        && let Ok(stem) = &stem
    {
        if exists && !confirm {
            let stem = stem.clone();
            runtime::with(|s| s.message = tr!("menu.save.exists", format!("{stem}.litematic"), tr!("menu.save.overwrite")));
            kept(|k| k.overwrite = Some(stem));
        } else {
            let msg = save(w, &typed, exists).unwrap_or_else(|e| tr!("error", e));
            runtime::with(|s| s.message = msg);
            kept(|k| k.overwrite = None);
        }
    }
}
