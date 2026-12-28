//! `/hm paste`: the selected placement put into the world at once with `/fill` and `/setblock`,
//! row by row from the bottom, a batch of commands each tick: full blocks first, then what hangs
//! on them (torches, doors, plants), then the block entities' data (`/data merge`).
//!
//! The commands go out with the player's own rights, so the player needs those of an operator.
//! A schematic is someone else's file: a block state in a command is the game's own (not the
//! file's text), and block entity data goes through `horizonmatica_core::paste`'s allowlist.

use crate::hands::Hands;
use crate::runtime::{self, display_name};
use crate::world::{StateId, World};
use mod_api::HostBlockStates;
use crate::store;
use horizonmatica_core::paste as plan;
use horizonmatica_core::verify::Status;
use horizonmatica_core::LayerMode;
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::{Duration, Instant};

/// How long a tick may spend working out the next rows.
const PLAN_BUDGET: Duration = Duration::from_millis(4);
/// Ticks between the last block and the first block entity data.
const DATA_WAIT: u64 = 20;
/// Commands sent per tick unless set (`/hm paste speed`).
pub const SPEED: u32 = 64;
/// The command feedback is off while pasting, or every command would say so in chat.
const FEEDBACK_RULE: &str = "send_command_feedback";

/// The paste under way.
struct Job {
    slot_id: u64,
    name: String,
    lo: [i32; 3],
    hi: [i32; 3],
    /// Air in the schematic clears what stands there too.
    replace: bool,
    /// 0: full cubes (and air with `replace`); 1: the rest, which hangs on them; 2: block entity
    /// data; 3: done.
    pass: u8,
    y: i32,
    z: i32,
    /// Pass 2's next block entity: (region, index).
    entity: (usize, usize),
    /// Pass 2 waits for this tick, so the blocks sent are in the world when their data comes.
    wait_until: u64,
    queue: VecDeque<String>,
    sent: u64,
    blocks: u64,
    unloaded: u64,
    unknown: u64,
    data_sent: u64,
    data_skipped: u64,
    /// Block entities whose data could run commands (command blocks, click events): left out.
    data_unsafe: u64,
}

#[derive(Default)]
struct Pasting {
    job: Option<Job>,
    /// Stopped by hand: the command feedback still has to be turned back on.
    restore_feedback: bool,
    /// Full cube or not, per game state (what goes in the first pass).
    cubes: HashMap<StateId, bool>,
}

thread_local! {
    static PASTING: RefCell<Pasting> = RefCell::new(Pasting::default());
}

fn pasting<R>(f: impl FnOnce(&mut Pasting) -> R) -> R {
    PASTING.with_borrow_mut(f)
}

/// The player's permission level as the game side saw it last tick.
static PERMISSION: AtomicU8 = AtomicU8::new(0);

/// Commands a tick, as set (`/hm paste speed`).
pub fn speed(w: &World<'_>) -> u32 {
    store::read_value(w, "paste_speed").and_then(|v| v.trim().parse::<u32>().ok()).map_or(SPEED, |v| v.clamp(1, 1000))
}

/// A paste of placement `slot_id` is under way.
pub fn busy_with(slot_id: u64) -> bool {
    pasting(|p| p.job.as_ref().is_some_and(|j| j.slot_id == slot_id))
}

pub fn active() -> bool {
    pasting(|p| p.job.is_some())
}

/// `/hm paste ...`.
pub fn command(w: &World<'_>, rest: &[&str]) -> Result<Vec<String>, String> {
    match rest {
        [] => Ok(vec![start(w, false)?]),
        ["replace"] => Ok(vec![start(w, true)?]),
        ["cancel" | "stop"] => Ok(vec![cancel()?]),
        ["status"] => {
            let lines: Vec<String> = hud_lines().into_iter().map(|(t, _)| t).collect();
            Ok(if lines.is_empty() { vec![tr!("chat.paste_none")] } else { lines })
        }
        ["speed"] => Ok(vec![tr!("chat.paste_speed", speed(w))]),
        ["speed", n] => {
            let n: u32 = n.parse().map_err(|_| tr!("err.not_number", tr!("word.paste_speed")))?;
            let n = n.clamp(1, 1000);
            store::write_value(w, "paste_speed", &n.to_string());
            Ok(vec![tr!("chat.paste_speed", n)])
        }
        _ => Err(tr!("err.usage_paste")),
    }
}

fn start(w: &World<'_>, replace: bool) -> Result<String, String> {
    if !w.in_world() {
        return Err(tr!("err.not_in_world"));
    }
    if PERMISSION.load(Ordering::Relaxed) < 2 {
        return Err(tr!("err.paste_permission"));
    }
    if active() {
        return Err(tr!("err.paste_busy"));
    }
    let (slot_id, name, lo, hi) = runtime::with(|s| {
        let slot = s.sel().ok_or_else(|| tr!("err.no_schematic"))?;
        let (lo, hi) = slot.placement.bounds();
        Ok::<_, String>((slot.id, display_name(&slot.placement), lo, hi))
    })?;
    pasting(|p| {
        p.job = Some(Job {
            slot_id,
            name: name.clone(),
            lo,
            hi,
            replace,
            pass: 0,
            y: lo[1],
            z: lo[2],
            entity: (0, 0),
            wait_until: 0,
            queue: VecDeque::from([format!("gamerule {FEEDBACK_RULE} false")]),
            sent: 0,
            blocks: 0,
            unloaded: 0,
            unknown: 0,
            data_sent: 0,
            data_skipped: 0,
            data_unsafe: 0,
        });
    });
    let d = [0, 1, 2].map(|i| hi[i] - lo[i] + 1);
    Ok(if replace { tr!("chat.paste_start_replace", name, d[0], d[1], d[2]) } else { tr!("chat.paste_start", name, d[0], d[1], d[2]) })
}

fn cancel() -> Result<String, String> {
    let job = pasting(|p| {
        let job = p.job.take()?;
        p.restore_feedback = true;
        Some(job)
    })
    .ok_or_else(|| tr!("chat.paste_none"))?;
    Ok(tr!("chat.paste_stopped", job.blocks, job.sent))
}

/// The HUD's line while a paste is under way.
pub fn hud_lines() -> Vec<(String, u32)> {
    pasting(|p| {
        let Some(j) = &p.job else { return Vec::new() };
        let what = match j.pass {
            0 => tr!("hud.paste_blocks", j.y),
            1 => tr!("hud.paste_attached", j.y),
            _ => tr!("hud.paste_data"),
        };
        vec![(tr!("hud.paste", j.name, what, j.blocks, j.sent), 0xFF55FF)]
    })
}

/// Once a client tick, from the game side: the next rows worked out and a batch sent.
pub fn step(h: &mut dyn Hands) {
    PERMISSION.store(h.permission_level(), Ordering::Relaxed);
    if pasting(|p| std::mem::take(&mut p.restore_feedback)) {
        let _ = h.host_mut().send_chat(&format!("/gamerule {FEEDBACK_RULE} true"));
    }
    let Some(slot_id) = pasting(|p| p.job.as_ref().map(|j| j.slot_id)) else { return };
    let now = runtime::with(|s| s.ticks);
    let speed = {
        let w = World::new(h.host());
        let Some(slot) = runtime::with(|s| s.slots.iter().position(|x| x.id == slot_id)) else {
            if let Ok(line) = cancel() {
                runtime::say(&tr!("chat.paste_unloaded", line));
            }
            return;
        };
        let speed = speed(&w) as usize;
        let started = Instant::now();
        while started.elapsed() < PLAN_BUDGET
            && pasting(|p| p.job.as_ref().is_some_and(|j| j.queue.len() < speed && j.pass < 3 && now >= j.wait_until))
        {
            plan_next(&w, slot, now);
        }
        speed
    };
    for _ in 0..speed {
        let Some(command) = pasting(|p| p.job.as_mut().and_then(|j| j.queue.pop_front())) else { break };
        if let Err(e) = h.host_mut().send_chat(&format!("/{command}")) {
            pasting(|p| {
                p.job = None;
                p.restore_feedback = true;
            });
            runtime::say(&tr!("chat.paste_failed", e));
            return;
        }
        pasting(|p| {
            if let Some(j) = p.job.as_mut() {
                j.sent += 1;
            }
        });
    }
    if !pasting(|p| p.job.as_ref().is_some_and(|j| j.pass >= 3 && j.queue.is_empty())) {
        return;
    }
    let _ = h.host_mut().send_chat(&format!("/gamerule {FEEDBACK_RULE} true"));
    let Some(job) = pasting(|p| p.job.take()) else { return };
    let mut line = tr!("chat.pasted", job.name, job.blocks, job.sent);
    if job.data_sent > 0 {
        line += &tr!("chat.pasted_data", job.data_sent);
    }
    if job.unloaded > 0 {
        line += &tr!("chat.pasted_unloaded", job.unloaded);
    }
    if job.unknown > 0 {
        line += &tr!("chat.pasted_unknown", job.unknown);
    }
    if job.data_skipped > 0 {
        line += &tr!("chat.pasted_skipped", job.data_skipped);
    }
    if job.data_unsafe > 0 {
        line += &tr!("chat.pasted_unsafe", job.data_unsafe);
    }
    runtime::say(&line);
}

/// Whether `id` is a full opaque cube: those go in the first pass, the rest hangs on them.
fn full_cube(w: &World<'_>, id: StateId) -> bool {
    if let Some(c) = pasting(|p| p.cubes.get(&id).copied()) {
        return c;
    }
    let c = w.host.block_states().is_solid_render(id).unwrap_or(false);
    pasting(|p| p.cubes.insert(id, c));
    c
}

/// One row of pass 0 or 1, or one block entity of pass 2, into the queue.
fn plan_next(w: &World<'_>, slot: usize, now: u64) {
    let Some((pass, y, z, lo, hi, replace)) = pasting(|p| p.job.as_ref().map(|j| (j.pass, j.y, j.z, j.lo, j.hi, j.replace))) else {
        return;
    };
    let layer = runtime::with(|s| s.layer);
    if pass == 2 {
        plan_data(w, slot, layer);
        return;
    }
    let mut cells: Vec<(i32, String)> = Vec::new();
    let (mut unloaded, mut unknown) = (0, 0);
    if layer.contains(y) {
        for x in lo[0]..=hi[0] {
            let p = [x, y, z];
            let Some((status, _, res)) = runtime::with(|s| runtime::quick_status_in(w, s, slot, p)) else { continue };
            if status == Status::Correct {
                continue;
            }
            if !w.loaded(p) {
                unloaded += u64::from(pass == 0);
                continue;
            }
            if res.air {
                if replace && pass == 0 {
                    cells.push((x, "minecraft:air".into()));
                }
                continue;
            }
            let Some(id) = res.id else {
                unknown += u64::from(pass == 0);
                continue;
            };
            if (pass == 0) == full_cube(w, id) {
                // The state as the game's registry names it, not as the file wrote it: a command
                // is built from it, and only a real block state may go in.
                match plan::command_state(&runtime::with(|s| s.blocks.state(w, id))) {
                    Some(state) => cells.push((x, state)),
                    None => unknown += 1,
                }
            }
        }
    }
    let commands = plan::row_commands(y, z, &cells);
    pasting(|p| {
        let Some(j) = p.job.as_mut() else { return };
        j.blocks += cells.len() as u64;
        j.unloaded += unloaded;
        j.unknown += unknown;
        j.queue.extend(commands);
        j.z += 1;
        if j.z > hi[2] {
            j.z = lo[2];
            j.y += 1;
        }
        if j.y > hi[1] {
            j.y = lo[1];
            j.pass += 1;
            if j.pass == 2 {
                j.wait_until = now + DATA_WAIT;
            }
        }
    });
}

/// The next block entity's data as `data merge block`, once its block stands in the world.
fn plan_data(w: &World<'_>, slot: usize, layer: LayerMode) {
    let Some((ri, bi)) = pasting(|p| p.job.as_ref().map(|j| j.entity)) else { return };
    // Where the block entity is, and its data as the paste may send it.
    let found = runtime::with(|s| {
        let p = &s.slots.get(slot)?.placement;
        let Some(region) = p.schematic.regions.get(ri) else { return Some(None) };
        let Some((local, tag)) = region.block_entities.get(bi) else { return Some(Some((None, ri + 1))) };
        let at = p.to_world([0, 1, 2].map(|i| region.min[i] + local[i]));
        Some(Some((Some((at, plan::block_entity_data(tag))), ri)))
    });
    let next = match found {
        None | Some(None) => {
            pasting(|p| {
                if let Some(j) = p.job.as_mut() {
                    j.pass = 3;
                }
            });
            return;
        }
        Some(Some((None, next_region))) => {
            pasting(|p| {
                if let Some(j) = p.job.as_mut() {
                    j.entity = (next_region, 0);
                }
            });
            return;
        }
        Some(Some((Some(next), _))) => next,
    };
    pasting(|p| {
        if let Some(j) = p.job.as_mut() {
            j.entity = (ri, bi + 1);
        }
    });
    let (at, data) = next;
    let Some(data) = data else { return };
    if !layer.contains(at[1]) {
        return;
    }
    // The block that stands there now gets the data: its state as the game's registry names it
    // decides what may go in, whatever the file says the data is for.
    let standing = match w.loaded(at).then(|| runtime::with(|s| runtime::quick_status_in(w, s, slot, at))).flatten() {
        Some((Status::Correct | Status::WrongState, _, _)) => w.block(at),
        _ => None,
    };
    let Some(id) = standing else {
        pasting(|p| {
            if let Some(j) = p.job.as_mut() {
                j.data_skipped += 1;
            }
        });
        return;
    };
    let block = runtime::with(|s| s.blocks.state(w, id)).name;
    // Sent with an op's rights from someone else's file: nothing that runs a command.
    if !plan::safe_data(&block, &data) {
        pasting(|p| {
            if let Some(j) = p.job.as_mut() {
                j.data_unsafe += 1;
            }
        });
        return;
    }
    let Some(command) = plan::data_command(at, &data) else { return };
    pasting(|p| {
        if let Some(j) = p.job.as_mut() {
            j.queue.push_back(command);
            j.data_sent += 1;
        }
    });
}
