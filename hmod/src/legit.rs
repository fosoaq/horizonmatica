//! The printer's legit style: it builds as a person does. The view turns to the next block the way
//! a hand turns it (it starts and ends slowly, bows a little, in whole mouse steps), the click is
//! the game's own use button on what the crosshair is on, the pace varies with a rest now and
//! then, it gives way to the player's mouse and keys, and crouches at edges. With the hidden look
//! only what the server sees turns (the head, for everyone else), the camera stays.
//!
//! What a click would place is asked of the game's placement as `hands.rs` does; the jobs are the
//! instant style's (`hands::print_jobs`), done in another order.

use crate::hands::{self, Click, Hands, Job, PlacementStage};
use crate::i18n::item_name;
use crate::runtime;
use crate::world::World;
use horizonmatica_core::human::{self, Crouch, Look, Order, Pacer, Rng, Style, Turn};
use horizonmatica_core::printer::{self, PrinterSettings};
use horizonmatica_core::verify::{self, Status};
use horizonmatica_core::BlockState;
use mod_api::ClientHost;
use std::cell::RefCell;
use std::time::{Duration, Instant};

/// Time the search for the next block may take per tick.
const PRINT_BUDGET: Duration = Duration::from_millis(3);
/// The player's own mouse, in degrees of late, that takes the view back from the printer.
const TAKEN_BACK: f32 = 2.0;

/// A block the hand is turning to.
struct Aim {
    p: [i32; 3],
    wanted: BlockState,
    item: Option<String>,
    job: Job,
    click: Click,
    turn: Turn,
    since: Instant,
}

/// The legit printer's hand: what it is turning to, and what keeps it off.
#[derive(Default)]
struct Legit {
    rng: Rng,
    pacer: Pacer,
    aim: Option<Aim>,
    /// The printer was at work last tick.
    on: bool,
    /// Through a server, as last seen (the frames turn the camera only then it isn't hidden).
    remote: bool,
    /// The view as the printer last saw or left it: a difference is the player's mouse.
    view: (f32, f32),
    /// The player's own mouse of late, in degrees.
    drift: f32,
    /// The yaw the player last pointed: the printer builds around it.
    anchor: f32,
    /// The look the server has, while it isn't the camera's (hidden look).
    server: Option<(f32, f32)>,
    /// Where the player stood last tick.
    stood: [f64; 3],
    paused_until: u64,
    /// No crouching before this tick: a block to set up needs a plain click.
    stand_until: u64,
    /// The tick of the last click: the game takes it the next one.
    clicked: u64,
    /// The look of the last tick, the one the server has been told.
    sent: (f32, f32),
    /// What was taken in hand can be used from this tick.
    ready_at: u64,
    /// The next block not before this tick.
    next_print: u64,
    /// A stack on its way from the inventory: the item and when it lands.
    fetching: Option<(String, u64)>,
    last_placed: Option<[i32; 3]>,
    /// The printer holds sneak.
    crouching: bool,
    /// The spot whose clicks didn't come out as wanted, and how often.
    misses: Option<([i32; 3], u8)>,
    /// A click with a forced target went out: the target goes the next tick.
    forced_click: bool,
}

thread_local! {
    static LEGIT: RefCell<Legit> = RefCell::new(Legit::default());
}

fn now() -> u64 {
    runtime::with(|s| s.ticks)
}

fn say_printer(note: impl Into<String>) {
    let note = note.into();
    runtime::with(|s| s.printer_note = note);
}

/// The printer's step for the legit style, each tick (from `hands::printer_step`). Whether the
/// style is legit (then the instant printer does nothing this tick).
pub fn step(h: &mut dyn Hands, on: bool, settings: &PrinterSettings) -> bool {
    let mut l = LEGIT.with_borrow_mut(std::mem::take);
    // The click went out last tick: its forced target goes.
    if std::mem::take(&mut l.forced_click) {
        h.force_hit(None);
    }
    l.remote = h.remote();
    let legit = settings.human.style == Style::Legit;
    let working = on && h.playing() && !h.spectator();
    if working && legit {
        legit_step(h, &mut l, settings);
    } else {
        stop(h, &mut l);
    }
    LEGIT.with_borrow_mut(|kept| *kept = l);
    legit
}

/// Lets go of everything the legit printer holds.
fn stop(h: &mut dyn Hands, l: &mut Legit) {
    l.on = false;
    l.aim = None;
    l.fetching = None;
    crouch(h, l, false);
    real_look(h, l);
}

/// Tells the server the camera's look again, when the hidden look left another there.
fn real_look(h: &mut dyn Hands, l: &mut Legit) {
    if l.server.take().is_some() && h.remote() {
        let (yaw, pitch) = h.look();
        h.send_look(yaw, pitch);
    }
}

/// Holds or lets go of sneak through the game's own key mapping, so the server hears it as from a
/// player.
fn crouch(h: &mut dyn Hands, l: &mut Legit, down: bool) {
    // A toggled sneak flips with each press, which a screen swallows: let go once it is closed.
    let toggles = h.host().input_options().toggle_crouch;
    if l.crouching == down || (toggles && !h.playing()) {
        return;
    }
    l.crouching = down;
    let host = h.host_mut();
    let _ = host.set_mapping_down("key.sneak", down || toggles);
    if toggles {
        let _ = host.set_mapping_down("key.sneak", false);
    }
}

/// Whether a step aside there is nothing to stand on.
fn near_edge(h: &dyn Hands) -> bool {
    let Some(at) = World::new(h.host()).position() else { return false };
    [[0.6, 0.0], [-0.6, 0.0], [0.0, 0.6], [0.0, -0.6]].iter().any(|[dx, dz]| {
        let (x, z) = ((at[0] + dx).floor() as i32, (at[2] + dz).floor() as i32);
        let y = (at[1] - 0.5).floor() as i32;
        h.facts([x, y, z]).air && h.facts([x, y - 1, z]).air
    })
}

/// One tick of the legit style: give way to the player, else turn to the next block, and click it
/// with the game's own button once the crosshair is on it.
fn legit_step(h: &mut dyn Hands, l: &mut Legit, settings: &PrinterSettings) {
    let now = now();
    let human = settings.human;
    let view = h.look();
    let Some(at) = World::new(h.host()).position() else { return };
    let walked = (0..3).map(|i| (at[i] - l.stood[i]).abs()).fold(0.0, f64::max) > 0.01;
    l.stood = at;
    if !l.on {
        l.on = true;
        l.rng = Rng::new(now ^ at[0].to_bits() ^ at[2].to_bits().rotate_left(17));
        (l.view, l.anchor, l.drift) = (view, view.0, 0.0);
        l.sent = view;
        l.ready_at = now;
        // Nobody starts in the same instant as they reach for the key.
        l.paused_until = now + u64::from(l.rng.int(6, 14));
        return;
    }
    let pause = now + u64::from(human.mouse_pause);
    l.drift += human::angle(l.view, view);
    l.view = view;
    if l.drift > TAKEN_BACK {
        (l.drift, l.anchor) = (0.0, view.0);
        l.aim = None;
        // The game tells the server the new look itself.
        l.server = None;
        l.paused_until = l.paused_until.max(pause);
        say_printer(tr!("printer.waiting_look"));
    }
    l.drift *= 0.8;
    if h.buttons_held() {
        l.aim = None;
        l.paused_until = l.paused_until.max(pause.max(now + 5));
    }
    let hidden = human.look == Look::Hidden && h.remote();
    // The server checks a walk against the look it was told, so the hidden look only stands.
    if walked && (hidden || !human.while_moving) {
        l.aim = None;
        l.fetching = None;
        real_look(h, l);
        l.paused_until = l.paused_until.max(now + 6);
        say_printer(tr!("printer.waiting_moving"));
    }
    let adjusting = l.aim.as_ref().is_some_and(|a| matches!(a.job, Job::Adjust(_)));
    let wants_crouch = match human.crouch {
        Crouch::Never => false,
        Crouch::Always => true,
        Crouch::Edges => near_edge(h),
    };
    let crouched = wants_crouch && !adjusting && now >= l.stand_until;
    if crouched != l.crouching {
        crouch(h, l, crouched);
        // The eyes come down or up: aim again once they have.
        l.aim = None;
        l.paused_until = l.paused_until.max(now + 4);
    }
    if now < l.paused_until || now <= l.clicked {
        if l.aim.is_none() {
            turn_back(h, l, human.turn_speed);
        }
        return;
    }
    if let Some((item, lands)) = l.fetching.clone() {
        if now >= lands {
            l.fetching = None;
            match h.take_in_hand(&item) {
                Err(e) => say_printer(format!("{}: {}", item_name(&item), hands::hand_error(e))),
                Ok(()) => l.ready_at = now + u64::from(human.inventory_delay / 2).max(1),
            }
        }
        return;
    }
    if l.aim.is_none() {
        start_aim(h, l, settings, hidden);
    }
    finish_aim(h, l, settings, hidden);
}

/// With nothing to do, the hidden look drifts back to the camera's.
fn turn_back(h: &mut dyn Hands, l: &mut Legit, speed: u32) {
    let Some(server) = l.server else { return };
    let real = h.look();
    let far = human::angle(server, real);
    let most = speed as f32 / 20.0;
    if far <= most {
        real_look(h, l);
        return;
    }
    let t = most / far;
    let look = (server.0 + human::shortest(real.0 - server.0) * t, server.1 + (real.1 - server.1) * t);
    h.send_look(look.0, look.1);
    l.server = Some(look);
}

/// Picks the next block and starts the turn to it.
fn start_aim(h: &mut dyn Hands, l: &mut Legit, settings: &PrinterSettings, hidden: bool) {
    let now = now();
    let human = settings.human;
    let Some(eye) = h.eye() else { return };
    let reach = settings.reach.min(h.reach());
    let sneak = h.crouching();
    let view = h.look();
    let from = if hidden { l.server.unwrap_or(view) } else { view };
    let step = human::mouse_step(f64::from(h.host().input_options().sensitivity));
    // A player's crosshair is never on air: no air place here.
    let (mut jobs, mut note) = hands::print_jobs(h, eye, reach, settings, false, sneak);
    if human.order == Order::Rows
        && let Some(last) = l.last_placed
    {
        let far = |p: [i32; 3]| (0..3).map(|i| (p[i] - last[i]).pow(2)).sum::<i32>();
        jobs.sort_by_key(|(class, _, y, other_item, order, p, ..)| (*class, *y, *other_item, far(*p), *order));
    }
    let mut behind = 0usize;
    let deadline = Instant::now() + PRINT_BUDGET;
    for (.., p, wanted, job) in jobs {
        if Instant::now() > deadline {
            break;
        }
        if !human::in_cone(eye, p, l.anchor, human.cone) {
            behind += 1;
            continue;
        }
        let item = match &job {
            Job::Adjust(_) => None,
            _ => match hands::item_for(h, &wanted) {
                Some(item) => Some(item),
                None => continue,
            },
        };
        if let Some(item) = &item
            && let Err(e) = hands::can_take(h, item)
        {
            note = format!("{}: {e}", item_name(item));
            runtime::with(|s| s.recent.mark(p, now));
            continue;
        }
        // A plain click sets a block up: stand up for it first.
        if matches!(job, Job::Adjust(_)) && sneak {
            if l.crouching {
                l.stand_until = now + 20;
                return;
            }
            note = tr!("printer.stand_up");
            continue;
        }
        let Some(click) = aim(h, eye, reach, p, &wanted, item.as_deref(), &job, from, step, sneak, &mut l.rng) else {
            let key = hands::stuck_key(h, eye, p, &wanted);
            runtime::with(|s| s.stuck.mark(p, key, now));
            note = tr!("printer.no_way", item_name(&wanted.name), p[0], p[1], p[2]);
            continue;
        };
        if let Some(item) = &item {
            let in_hotbar = (0..9).any(|i| h.slot_item(i).as_deref() == Some(item.as_str()));
            if !in_hotbar && !h.creative() {
                // Opening the inventory, finding the stack and closing it takes a moment.
                l.fetching = Some((item.clone(), now + u64::from(human.inventory_delay.div_ceil(2))));
                say_printer(tr!("printer.fetching", item_name(item)));
                return;
            }
            match hands::select(h, item) {
                Err(e) => {
                    note = format!("{}: {}", item_name(item), hands::hand_error(e));
                    runtime::with(|s| s.recent.mark(p, now));
                    continue;
                }
                Ok(true) => l.ready_at = now + u64::from(human.switch_delay.max(1)),
                Ok(false) => {}
            }
        }
        let turn = Turn::new(from, (click.yaw, click.pitch), human.turn_speed, step, &mut l.rng);
        l.aim = Some(Aim { p, wanted, item, job, click, turn, since: Instant::now() });
        return;
    }
    // What a turn of the player's would let it do comes before what waits anyway.
    if behind > 0 {
        note = tr!("printer.behind", behind);
    }
    if !note.is_empty() {
        say_printer(note);
    }
    turn_back(h, l, human.turn_speed);
}

/// Turns on; once there, the server has heard of it and the pause is over, checks what the
/// crosshair is on and clicks.
fn finish_aim(h: &mut dyn Hands, l: &mut Legit, settings: &PrinterSettings, hidden: bool) {
    let now = now();
    let Some(aim) = &l.aim else { return };
    let elapsed = aim.since.elapsed().as_secs_f32();
    let (look, there) = (aim.turn.at(elapsed), aim.turn.done(elapsed));
    if hidden {
        if l.server != Some(look) {
            h.send_look(look.0, look.1);
            l.server = Some(look);
        }
    } else {
        let _ = h.host_mut().set_local_rotation(look.0, look.1);
        l.view = look;
    }
    // The click goes a tick after the look it is made with was sent.
    if std::mem::replace(&mut l.sent, look) != look || !there {
        return;
    }
    if now < l.ready_at || now < l.next_print {
        return;
    }
    let Some(aim) = l.aim.take() else { return };
    let Some(eye) = h.eye() else { return };
    let reach = settings.reach.min(h.reach());
    let (p, wanted) = (aim.p, &aim.wanted);
    let status = hands::status_at(h, p).map(|(status, _)| status);
    let still = match aim.job {
        Job::Place => status == Some(Status::Missing),
        _ => status == Some(Status::WrongState),
    };
    if !still {
        return;
    }
    let sneak = h.crouching();
    let hit = h.clip_ray(eye, runtime::view_vector(look.0, look.1), reach).filter(|hit| hit.pos == aim.click.hit.pos);
    let good = match (hit, &aim.job, &aim.item) {
        (Some(hit), Job::Adjust(_), _) => (hit.pos == p).then_some(hit),
        (Some(hit), job, Some(item)) => {
            let stage = match job {
                Job::Stack => hands::actual(h, p).and_then(|actual| verify::stack_remaining(wanted, &actual)).map(PlacementStage::Stack),
                _ => Some(PlacementStage::PrinterFirst),
            };
            let does = stage.is_some_and(|stage| {
                hands::wanted_id(h, wanted).is_some_and(|id| hands::would_place(h, p, wanted, id, item, &hit, look.0, look.1, sneak, stage))
            });
            does.then_some(hit)
        }
        _ => None,
    };
    let held = hands::held(h);
    let Some(hit) = good.filter(|_| aim.item.is_none() || aim.item == held) else {
        let misses = l.misses.filter(|(at, _)| *at == p).map_or(0, |(_, n)| n) + 1;
        l.misses = Some((p, misses));
        if misses >= 3 {
            let key = hands::stuck_key(h, eye, p, wanted);
            runtime::with(|s| s.stuck.mark(p, key, now));
        }
        return;
    };
    if h.entity_targeted() {
        runtime::with(|s| s.recent.mark(p, now));
        say_printer(tr!("printer.in_the_way"));
        return;
    }
    if hidden {
        h.force_hit(Some(&hit));
        l.forced_click = true;
    }
    if let Err(e) = h.host_mut().click_mapping("key.use") {
        say_printer(tr!("printer.click_failed", format!("{e:?}")));
        return;
    }
    l.clicked = now;
    l.misses = None;
    let (delay, rest) = l.pacer.after_block(&mut l.rng, settings.interval, &settings.human);
    let what = match aim.job {
        Job::Place => tr!("printer.placed", item_name(&wanted.name)),
        Job::Stack => tr!("printer.stacked", item_name(&wanted.name)),
        Job::Adjust(n) => tr!("printer.adjusted", item_name(&wanted.name), n),
    };
    if rest > 0 {
        l.paused_until = now + u64::from(delay + rest);
    }
    let adjusted = matches!(aim.job, Job::Adjust(_));
    if !adjusted {
        l.last_placed = Some(p);
    }
    let remote = h.remote();
    runtime::with(|s| {
        // An adjusted block gets its next click soon; on a server once its answer is in.
        if !adjusted {
            s.placed += 1;
            s.recent.mark(p, now);
        } else if remote {
            s.recent.mark(p, now);
        }
        s.printer_note = tr!("printer.at", what, p[0], p[1], p[2]);
    });
    l.next_print = now + u64::from(delay);
}

/// Each frame (`render_frame_pre`): the camera a little further along its turn, so it moves as
/// smoothly as by hand.
pub fn frame(host: &mut dyn ClientHost) {
    if !host.playing() {
        return;
    }
    let Some([yaw, pitch]) = host.local_rotation() else { return };
    let view = (yaw, pitch);
    let human = runtime::with(|s| s.settings.printer_on.then_some(s.settings.printer.human));
    let look = LEGIT.with_borrow_mut(|l| {
        let human = human?;
        if human.style != Style::Legit || (human.look == Look::Hidden && l.remote) {
            return None;
        }
        l.aim.as_ref()?;
        // The player's mouse since the last frame stays counted; past a point the view is theirs.
        l.drift += human::angle(l.view, view);
        l.view = view;
        if l.drift > TAKEN_BACK {
            return None;
        }
        let aim = l.aim.as_ref()?;
        let look = aim.turn.at(aim.since.elapsed().as_secs_f32());
        l.view = look;
        Some(look)
    });
    if let Some(look) = look {
        let _ = host.set_local_rotation(look.0, look.1);
    }
}

/// Whether `p` is empty, so a click can only come through one of its neighbours' faces.
fn is_open(h: &dyn Hands, p: [i32; 3]) -> bool {
    h.facts(p).air
}

/// A look the mouse can reach from `from`, and the click the crosshair then gives, that does `job`
/// at `p`: points across the faces in view, the ones asking the least turn first, never quite the
/// same one twice.
#[allow(clippy::too_many_arguments)]
fn aim(
    h: &mut dyn Hands,
    eye: [f64; 3],
    reach: f64,
    p: [i32; 3],
    wanted: &BlockState,
    item: Option<&str>,
    job: &Job,
    from: (f32, f32),
    step: f32,
    sneak: bool,
    rng: &mut Rng,
) -> Option<Click> {
    const GRID: [f64; 5] = [0.0, -0.18, 0.18, -0.36, 0.36];
    let wanted_id = hands::wanted_id(h, wanted)?;
    let open = is_open(h, p);
    // Where to look, how much it asks of the hand, and the block the ray has to meet.
    let mut points: Vec<(f32, (f32, f32), [i32; 3])> = Vec::new();
    let mut add = |point: [f64; 3], off_centre: f64, target: [i32; 3], rng: &mut Rng| {
        let (yaw, pitch) = hands::yaw_pitch(eye, point);
        let look = human::reachable(from, (yaw, pitch), step);
        let cost = human::angle(from, look) + 10.0 * off_centre as f32 + rng.range(0.0, 8.0) as f32;
        points.push((cost, look, target));
    };
    for f in printer::FACES {
        let target = if matches!(job, Job::Place) {
            let support = [p[0] + f[0], p[1] + f[1], p[2] + f[2]];
            if (open && !(printer::face_fits(wanted, f) && printer::face_in_view(eye, reach, p, f))) || !hands::clickable(h, support, sneak) {
                continue;
            }
            support
        } else {
            p
        };
        let centre = [0, 1, 2].map(|i| f64::from(p[i]) + 0.5 + f64::from(f[i]) * 0.5);
        let (_, u, v) = hands::face_axes(f);
        for du in GRID {
            for dv in GRID {
                let mut point = centre;
                point[u] += du + rng.range(-0.07, 0.07);
                point[v] += dv + rng.range(-0.07, 0.07);
                add(point, du.abs() + dv.abs(), target, rng);
            }
        }
    }
    // A repeater or comparator is a thin plate on the floor of its cell.
    if matches!(job, Job::Adjust(_)) {
        for _ in 0..8 {
            let point = [f64::from(p[0]) + rng.range(0.2, 0.8), f64::from(p[1]) + 0.08, f64::from(p[2]) + rng.range(0.2, 0.8)];
            add(point, 0.0, p, rng);
        }
    }
    points.sort_by(|a, b| a.0.total_cmp(&b.0));
    let stack = match job {
        Job::Stack => Some(PlacementStage::Stack(hands::actual(h, p).and_then(|actual| verify::stack_remaining(wanted, &actual))?)),
        _ => None,
    };
    for (_, look, target) in points {
        let dir = runtime::view_vector(look.0, look.1);
        let Some(hit) = h.clip_ray(eye, dir, reach) else { continue };
        if hit.pos != target && hit.pos != p {
            continue;
        }
        let does = match (job, item) {
            (Job::Adjust(_), _) => hit.pos == p,
            (Job::Stack, Some(item)) => {
                hit.pos == p && stack.is_some_and(|stage| hands::would_place(h, p, wanted, wanted_id, item, &hit, look.0, look.1, sneak, stage))
            }
            (Job::Place, Some(item)) => hands::would_place(h, p, wanted, wanted_id, item, &hit, look.0, look.1, sneak, PlacementStage::PrinterFirst),
            _ => false,
        };
        if does {
            return Some(Click { yaw: look.0, pitch: look.1, hit, sneak });
        }
    }
    None
}
