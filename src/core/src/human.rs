//! How the printer moves and waits in its legit style: the turn of the view from one look to
//! another, the pauses between blocks, and the player's settings for both. Game-free.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Style {
    /// The view turns as a hand turns it and the click is the game's own, on what the crosshair
    /// is on.
    #[default]
    Legit,
    /// The click carries its own look for one tick: fast, and easy to tell from a player.
    Instant,
}

/// Whose view turns in the legit style.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Look {
    /// The player's camera.
    #[default]
    Camera,
    /// Only what the server (and so everyone else) sees; standing still only.
    Hidden,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Crouch {
    Never,
    /// Next to a drop.
    #[default]
    Edges,
    Always,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Order {
    /// Next to the block placed last, as a builder lays a row.
    #[default]
    Rows,
    /// Nearest to the eyes.
    Nearest,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Human {
    pub style: Style,
    pub look: Look,
    /// The pause between blocks varies by up to this many ticks either way.
    pub jitter: u32,
    /// How fast the view turns, in degrees a second.
    pub turn_speed: u32,
    /// Ticks between taking another slot in hand and using it.
    pub switch_delay: u32,
    /// Ticks a block takes to get from the inventory into the hotbar.
    pub inventory_delay: u32,
    /// A longer pause about every this many blocks (0: never), about `rest_ticks` long.
    pub rest_every: u32,
    pub rest_ticks: u32,
    /// Blocks are placed only this many degrees wide around where the player pointed (360: all
    /// round).
    pub cone: u32,
    pub while_moving: bool,
    /// Ticks the printer keeps off after the player moves the mouse or clicks.
    pub mouse_pause: u32,
    pub crouch: Crouch,
    pub order: Order,
}

impl Human {
    /// A person building with care.
    pub const CALM: Self = Self {
        style: Style::Legit,
        look: Look::Camera,
        jitter: 2,
        turn_speed: 330,
        switch_delay: 5,
        inventory_delay: 20,
        rest_every: 40,
        rest_ticks: 30,
        cone: 200,
        while_moving: false,
        mouse_pause: 20,
        crouch: Crouch::Edges,
        order: Order::Rows,
    };

    /// A practised builder in a hurry.
    pub const BRISK: Self = Self {
        jitter: 1,
        turn_speed: 660,
        switch_delay: 2,
        inventory_delay: 10,
        rest_every: 0,
        cone: 360,
        mouse_pause: 10,
        crouch: Crouch::Never,
        ..Self::CALM
    };

    /// Ticks between blocks that go with [`Self::CALM`] and [`Self::BRISK`].
    pub const CALM_INTERVAL: u32 = 5;
    pub const BRISK_INTERVAL: u32 = 3;

    /// A preset by name, with its interval. Style and look stay as they are.
    pub fn preset(self, name: &str) -> Option<(u32, Self)> {
        let (interval, preset) = match name {
            "calm" => (Self::CALM_INTERVAL, Self::CALM),
            "brisk" => (Self::BRISK_INTERVAL, Self::BRISK),
            _ => return None,
        };
        Some((interval, Self { style: self.style, look: self.look, ..preset }))
    }
}

impl Default for Human {
    fn default() -> Self {
        Self::CALM
    }
}

/// A small generator (xorshift): pauses and aim points that don't repeat. Not for secrets.
#[derive(Clone, Copy, Debug)]
pub struct Rng(u64);

impl Default for Rng {
    fn default() -> Self {
        Self::new(0x9E37_79B9_7F4A_7C15)
    }
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed | 1)
    }

    fn step(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// From 0 up to (not with) 1.
    pub fn unit(&mut self) -> f64 {
        (self.step() >> 11) as f64 / (1u64 << 53) as f64
    }

    pub fn range(&mut self, low: f64, high: f64) -> f64 {
        low + self.unit() * (high - low)
    }

    /// From `low` to `high`, both included.
    pub fn int(&mut self, low: u32, high: u32) -> u32 {
        low + (self.unit() * f64::from(high.saturating_sub(low) + 1)) as u32
    }
}

/// The pauses between blocks.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pacer {
    placed: u32,
    next_rest: u32,
}

impl Pacer {
    /// Ticks to wait after a block before the next click, and ticks to rest on top (0 mostly).
    pub fn after_block(&mut self, rng: &mut Rng, interval: u32, human: &Human) -> (u32, u32) {
        let delay = rng.int(interval.saturating_sub(human.jitter).max(1), interval.max(1) + human.jitter);
        if human.rest_every == 0 {
            self.placed = 0;
            return (delay, 0);
        }
        self.placed += 1;
        let around = |rng: &mut Rng, n: u32| rng.int((n * 3 / 5).max(1), (n * 7 / 5).max(1));
        if self.next_rest == 0 || self.next_rest > human.rest_every * 7 / 5 {
            self.next_rest = around(rng, human.rest_every);
        }
        if self.placed < self.next_rest {
            return (delay, 0);
        }
        self.placed = 0;
        self.next_rest = around(rng, human.rest_every);
        (delay, around(rng, human.rest_ticks))
    }
}

/// The smallest turn a mouse makes at a sensitivity, in degrees (`MouseHandler.turnPlayer`).
pub fn mouse_step(sensitivity: f64) -> f32 {
    let f = sensitivity * 0.6 + 0.2;
    (f * f * f * 8.0 * 0.15) as f32
}

/// `degrees` as the shortest turn, from -180 to 180.
pub fn shortest(degrees: f32) -> f32 {
    (degrees + 180.0).rem_euclid(360.0) - 180.0
}

/// Degrees between two looks (yaw, pitch).
pub fn angle(a: (f32, f32), b: (f32, f32)) -> f32 {
    shortest(b.0 - a.0).hypot(b.1 - a.1)
}

/// The look a mouse reaches from `from` when it means `to`: whole mouse steps, the short way
/// round, the yaw not wrapped (the game's isn't).
pub fn reachable(from: (f32, f32), to: (f32, f32), step: f32) -> (f32, f32) {
    let whole = |d: f32| if step > 0.0 { (d / step).round() * step } else { d };
    (from.0 + whole(shortest(to.0 - from.0)), (from.1 + whole(to.1 - from.1)).clamp(-90.0, 90.0))
}

/// A turn of the view as a hand makes it: it starts and ends slowly, takes longer the farther it
/// goes, and doesn't follow a straight line.
#[derive(Clone, Copy, Debug)]
pub struct Turn {
    from: (f32, f32),
    to: (f32, f32),
    /// How far the path bows sideways halfway, in degrees.
    bow: f32,
    seconds: f32,
    step: f32,
}

impl Turn {
    /// `to` should be [`reachable`] from `from`.
    pub fn new(from: (f32, f32), to: (f32, f32), speed: u32, step: f32, rng: &mut Rng) -> Self {
        let far = angle(from, to);
        let seconds = (0.08 + far / speed.max(1) as f32) * rng.range(0.85, 1.2) as f32;
        let bow = (far * rng.range(-0.07, 0.07) as f32).clamp(-6.0, 6.0);
        Self { from, to, bow, seconds, step }
    }

    pub fn end(&self) -> (f32, f32) {
        self.to
    }

    pub fn done(&self, elapsed: f32) -> bool {
        elapsed >= self.seconds
    }

    /// The look `elapsed` seconds into the turn.
    pub fn at(&self, elapsed: f32) -> (f32, f32) {
        if self.done(elapsed) {
            return self.to;
        }
        let t = (elapsed / self.seconds).clamp(0.0, 1.0);
        let done = t * t * t * (10.0 - 15.0 * t + 6.0 * t * t);
        let (dy, dp) = (self.to.0 - self.from.0, self.to.1 - self.from.1);
        let long = dy.hypot(dp).max(1e-3);
        let side = self.bow * (std::f32::consts::PI * done).sin();
        let ideal = (self.from.0 + dy * done - dp / long * side, self.from.1 + dp * done + dy / long * side);
        reachable(self.from, ideal, self.step)
    }
}

/// Whether the block at `p` is within `cone` degrees around the yaw `anchor`, seen from above.
/// Blocks right under or over the player always are.
pub fn in_cone(eye: [f64; 3], p: [i32; 3], anchor: f32, cone: u32) -> bool {
    let (dx, dz) = (f64::from(p[0]) + 0.5 - eye[0], f64::from(p[2]) + 0.5 - eye[2]);
    if cone >= 360 || dx.hypot(dz) < 1.2 {
        return true;
    }
    let yaw = (-dx).atan2(dz).to_degrees() as f32;
    shortest(yaw - anchor).abs() <= cone as f32 / 2.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turns_the_short_way_in_mouse_steps() {
        let step = mouse_step(0.5);
        assert!((step - 0.15).abs() < 1e-6);
        // From 350 to 10 degrees is 20 to the right, and the yaw keeps counting up.
        let end = reachable((350.0, 0.0), (10.0, 30.0), step);
        assert!((end.0 - 370.0).abs() <= step && (end.1 - 30.0).abs() <= step);
        assert!(((end.0 - 350.0) / step).fract().abs() < 1e-3);
    }

    #[test]
    fn a_turn_starts_and_ends_slowly() {
        let mut rng = Rng::new(7);
        let step = 0.15;
        let end = reachable((0.0, 0.0), (90.0, 20.0), step);
        let turn = Turn::new((0.0, 0.0), end, 330, step, &mut rng);
        assert!(!turn.done(0.1));
        assert!(turn.done(1.0));
        assert_eq!(turn.at(1.0), end);
        assert!(angle((0.0, 0.0), turn.at(0.0)) < 0.01);
        let near = angle((0.0, 0.0), turn.at(0.03));
        let mid = angle(turn.at(0.15), turn.at(0.18));
        assert!(near < mid, "{near} {mid}");
        // Longer turns take longer.
        let short = Turn::new((0.0, 0.0), (5.0, 0.0), 330, step, &mut Rng::new(7));
        assert!(short.done(0.15));
    }

    #[test]
    fn pauses_vary_and_rests_come() {
        let mut rng = Rng::new(3);
        let mut pacer = Pacer::default();
        let human = Human::CALM;
        let mut rests = 0;
        let mut seen = std::collections::HashSet::new();
        for _ in 0..400 {
            let (delay, rest) = pacer.after_block(&mut rng, 5, &human);
            assert!((3..=7).contains(&delay), "{delay}");
            seen.insert(delay);
            if rest > 0 {
                assert!((18..=42).contains(&rest), "{rest}");
                rests += 1;
            }
        }
        assert!(seen.len() >= 4);
        assert!((5..=20).contains(&rests), "{rests}");
        let never = Human { rest_every: 0, ..human };
        assert!((0..200).all(|_| pacer.after_block(&mut rng, 5, &never).1 == 0));
    }

    #[test]
    fn cone_around_where_the_player_pointed() {
        let eye = [0.5, 65.6, 0.5];
        // Yaw 0 looks south (+z).
        assert!(in_cone(eye, [0, 64, 3], 0.0, 200));
        assert!(in_cone(eye, [3, 64, 0], 0.0, 200));
        assert!(!in_cone(eye, [0, 64, -3], 0.0, 200));
        assert!(in_cone(eye, [0, 64, -3], 180.0, 200));
        assert!(in_cone(eye, [0, 64, -3], 0.0, 360));
        assert!(in_cone(eye, [0, 63, -1], 0.0, 60), "under the feet");
    }

    #[test]
    fn presets_keep_the_style() {
        let instant = Human { style: Style::Instant, look: Look::Hidden, ..Human::CALM };
        let (interval, brisk) = instant.preset("brisk").unwrap();
        assert_eq!(interval, Human::BRISK_INTERVAL);
        assert_eq!((brisk.style, brisk.look, brisk.cone), (Style::Instant, Look::Hidden, 360));
        assert!(instant.preset("nope").is_none());
    }
}
