//! The numbers, apart from the title so they can be tested.

/// The title's handle for a person or a vehicle: two cells.
pub type Who = (u64, u64);

pub const LEVEL_NAMES: [&str; 6] = ["50 %", "75 %", "Game's own", "125 %", "150 %", "200 %"];
pub const LEVELS: [f32; 6] = [0.5, 0.75, 1.0, 1.25, 1.5, 2.0];
pub const HIT_NAMES: [&str; 4] = ["Half", "Game's own", "Harder (x1.5)", "Brutal (x2)"];
pub const HITS: [f32; 4] = [0.5, 1.0, 1.5, 2.0];

/// How busy the hour is: quiet in the dead of night, thinner late and early, rush hours morning and afternoon. Each
/// hour passes into the next minute by minute.
pub fn by_clock(hour: u32, minute: u32) -> f32 {
    let on_the_hour = |h: u32| match h % 24 {
        1..=4 => 0.5,
        0 | 5 | 23 => 0.75,
        7..=9 | 16..=18 => 1.25,
        _ => 1.0,
    };
    let (now, next) = (on_the_hour(hour), on_the_hour(hour + 1));
    now + (next - now) * minute.min(60) as f32 / 60.0
}

/// How rain (the title's rain level, 0 to 1) empties the streets: `keeps` is the share still out in a downpour.
pub fn by_rain(rain: f32, keeps: f32) -> f32 {
    1.0 - (1.0 - keeps) * if rain.is_finite() { rain.clamp(0.0, 1.0) } else { 0.0 }
}

/// How a wanted level (stars, 0 to 5) empties the streets: `per_star` is the share lost with each star.
pub fn by_wanted(stars: i32, per_star: f32) -> f32 {
    1.0 - per_star * stars.clamp(0, 5) as f32
}

/// How long a glance lasts, in milliseconds: one to two seconds from afar, up to about five from right beside you.
pub fn glance_ms(dist: f32, r: u64) -> u32 {
    let near = 1.0 - (dist / NOTICE_M).clamp(0.0, 1.0);
    1000 + (near * 3000.0) as u32 + (r % 1000) as u32
}

/// The multiplier to send this frame for a level, the hour and minute (`None`: the clock does not matter), the shares the
/// rain and the wanted level leave, and the share of the extra that slow frames leave (see `Pace`), or `None` when it
/// comes to the game's own density, so that nothing of the game's is touched.
pub fn density(level: usize, clock: Option<(u32, u32)>, rain: f32, wanted: f32, extra: f32) -> Option<f32> {
    let level = LEVELS[level.min(LEVELS.len() - 1)];
    let m = level * clock.map_or(1.0, |(h, m)| by_clock(h, m)) * rain;
    // whoever asked for more gets no fewer than the game's own: the game has its nights and its rain too
    let m = if level > 1.0 { m.max(1.0) } else { m };
    let m = wanted * if m > 1.0 { 1.0 + (m - 1.0) * extra } else { m };
    ((m - 1.0).abs() > 0.001).then_some(m)
}

/// The next number for the people, in steps of an eighth: for each new one the title draws the size of every group on the
/// street again. `was` is the one before, which stays until `m` is well past the middle between two steps.
pub fn in_steps(was: f32, m: f32) -> f32 {
    if (m - was).abs() < 0.08 { was } else { (m * 8.0).round() / 8.0 }
}

pub const FRAME_NAMES: [&str; 5] = ["Keep them all", "Below 25 fps", "Below 30 fps", "Below 40 fps", "Below 60 fps"];
pub const FRAME_RATES: [f32; 5] = [0.0, 25.0, 30.0, 40.0, 60.0];

/// Eases off what is added on top of the game's own number of people and vehicles while frames are slow.
#[derive(Default)]
pub struct Pace {
    slow: f32,  // how many of the latest frames (some fifty) were slow, 0 to 1: a lone hitch does not count for much
    eased: f32, // how much of the extra is taken away, 0 to 1
}

impl Pace {
    /// One frame of `dt` seconds. `fps` is the frame rate to hold (0: never ease off). The share of the extra to keep, 0 to 1.
    pub fn frame(&mut self, dt: f32, fps: f32) -> f32 {
        let slow = fps > 0.0 && dt * fps > 1.1; // a tenth over the frame's time is still on time
        self.slow += (if slow { 1.0 } else { 0.0 } - self.slow) * 0.02;
        // gone in ten seconds, back in a minute; in between nothing moves, so it does not swing to and fro
        let step = if self.slow > 0.5 { 0.1 } else if self.slow < 0.2 { -1.0 / 60.0 } else { 0.0 };
        self.eased = (self.eased + step * dt.min(0.1)).clamp(0.0, 1.0);
        1.0 - self.eased
    }
}

/// For a value the game keeps once set: what to send now, if anything. Anything but the game's own (1.0) is sent each time
/// this is asked, in case a script of the game's has set it back; the game's own is sent once, to undo a change.
pub fn keep(changed: &mut bool, want: f32) -> Option<f32> {
    let send = *changed || want != 1.0;
    *changed = want != 1.0;
    send.then_some(want)
}

pub const TEMPER_NAMES: [&str; 4] = ["Game's own", "Calm", "Mixed: mostly calm, a few hotheads", "Aggressive"];
pub const NOTICE_NAMES: [&str; 3] = ["Off", "Some people", "Most people"];
/// People this close (metres) may glance at you.
pub const NOTICE_M: f32 = 7.0;

/// A driver's character for random number `r`: (ability 0.5 to 1, aggressiveness 0 to 1), by the temper setting
/// (1 calm, 2 mixed, 3 aggressive). Mixed squares the draw, so most are calm and a few are not.
/// `mood` scales the aggressiveness (see `mood`); the result stays within 0 to 1.
pub fn driver(temper: usize, mood: f32, r: u64) -> (f32, f32) {
    let (u, v) = ((r & 0xFFFF) as f32 / 65535.0, ((r >> 16) & 0xFFFF) as f32 / 65535.0);
    let aggressive = match temper {
        1 => 0.3 * v,
        3 => 0.5 + 0.5 * v,
        _ => v * v,
    };
    (0.5 + 0.5 * u, (aggressive * mood).clamp(0.0, 1.0))
}

/// The mood on the roads: pushier late at night (23 to 04, a third more), and down to half as pushy in a downpour.
pub fn mood(hour: Option<u32>, rain: f32) -> f32 {
    let night = if hour.is_some_and(|h| matches!(h % 24, 23 | 0..=4)) { 1.33 } else { 1.0 };
    night * by_rain(rain, 0.5)
}

pub fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// Whether someone at `at` who faces `facing` has `to` in view: in the half of the world in front of them, on about the same floor.
pub fn sees(at: [f32; 3], facing: [f32; 3], to: [f32; 3]) -> bool {
    (to[0] - at[0]) * facing[0] + (to[1] - at[1]) * facing[1] > 0.0 && (to[2] - at[2]).abs() < 2.5
}

/// As good as a random number, but always the same one for the same person.
pub fn own_number(who: Who) -> u64 {
    // handles may differ in a few bits only: one round of splitmix64 spreads them over all
    let mut r = (who.0 ^ who.1.rotate_left(32)).wrapping_add(0x9E37_79B9_7F4A_7C15);
    r = (r ^ (r >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    r = (r ^ (r >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    r ^ (r >> 31)
}

/// What someone is like: how little others interest them (0 to 99), and how close (metres) you come before you catch
/// their eye.
pub fn nature(who: Who) -> (u64, f32) {
    let r = own_number(who);
    (r % 100, NOTICE_M * (0.5 + 0.5 * (r >> 48) as f32 / 65535.0))
}

/// Whether someone who cares that little (see `nature`) notices you (level 1: three in ten do, 2: seven in ten).
/// Each wanted star adds fifteen in a hundred, up to 95: a wanted face draws eyes. Off stays off.
pub fn notices(level: usize, stars: i32, cares_little: u64) -> bool {
    let chance = [0, 30, 70][level.min(2)];
    let chance = if chance == 0 { 0 } else { (chance + 15 * stars.clamp(0, 5) as u64).min(95) };
    cares_little < chance
}

pub const AIM_NAMES: [&str; 4] = ["Game's own", "Poor shots", "Good shots", "Deadly"];
pub const YIELD_NAMES: [&str; 3] = ["Game's own", "Some give up", "Most give up"];

/// For those who fight you, by the setting: what multiplies how often their shots hit, and how fast they are told to fire,
/// in hundredths of the usual. The title has them fire at the average of that and their own pace.
pub const AIMS: [(f32, u64); 4] = [(1.0, 100), (0.35, 10), (1.5, 120), (2.5, 200)];

/// Whether someone you aim a gun at puts their hands up (level 1: four in ten, 2: eight in ten); the rest do as the game has them.
pub fn yields(level: usize, r: u64) -> bool {
    r % 100 < [0, 40, 80][level.min(2)]
}

/// How long hands are told to stay up at a time. The title allows twenty seconds at most.
pub const HANDS_MS: u64 = 10_000;
const HANDS_S: f64 = HANDS_MS as f64 / 1000.0;

/// Someone who gave up at gunpoint.
pub struct Held {
    pub who: Who,
    pub up: bool, // whether the title was seen to have them do it, for the log
    health: i32,  // when they gave up
    aimed: f64,   // when the gun was last on them
    ran: f64,     // when their task was last seen to go on
    until: f64,   // when it ends
}

/// What to do now with someone who gave up.
#[derive(Clone, Copy)]
pub enum Next {
    Wait,
    Again, // the time is running out with the gun still on them: set it back
    Free,  // their task does not go on: whatever they do now is their own affair
    Flee,
}

impl Held {
    pub fn new(who: Who, health: i32, now: f64) -> Self {
        Self { who, up: false, health, aimed: now, ran: now, until: now + HANDS_S }
    }

    /// `aimed`: whether the gun is on them now. `runs`: whether their task goes on.
    pub fn step(&mut self, now: f64, aimed: bool, runs: bool, health: i32) -> Next {
        if aimed { self.aimed = now }
        if runs { self.ran = now }
        if health < self.health || now - self.aimed > 1.5 {
            Next::Flee
        } else if now - self.ran > 3.0 {
            Next::Free
        } else if aimed && runs && self.until - now < HANDS_S / 2.0 {
            self.until = now + HANDS_S;
            Next::Again
        } else {
            Next::Wait
        }
    }
}

/// What TASK_LOOK_AT_ENTITY wants to know about its target, laid out as the title reads it.
#[repr(align(16))]
pub struct LookAt(pub [u32; 32]);

/// For a look of `ms` milliseconds at the head of `who`.
pub fn look_at(who: Who, ms: u32) -> LookAt {
    let mut d = [0; 32];
    d[2] = 0.65f32.to_bits(); // metres up from the middle of the body; before it: to the right, ahead
    (d[4], d[5], d[6], d[7]) = (who.0 as u32, (who.0 >> 32) as u32, who.1 as u32, (who.1 >> 32) as u32);
    d[8] = u32::MAX; // no bone
    d[11] = ms;
    d[13..27].copy_from_slice(&[1, 1, 1, 0, 3, 2, 2, 0, 0, 0, 3, 2, 3, 3]); // the title's usual limits for eyes, head and body
    LookAt(d)
}

/// The handles in the title's managed array at `arr`, as its GET_PED_NEARBY natives leave it: how many (+0x08) and room
/// for how many (+0x0C), the size of an entry (+0x10), and the entries from +0x28, two cells each. At most `max`, and
/// none when the array cannot be believed.
pub fn handles(read: impl Fn(usize) -> Option<u64>, arr: usize, max: usize) -> Vec<Who> {
    let head = |at: usize| if arr < 0x10000 { None } else { read(arr + at) }.map_or(0, |v| v as u32 as usize);
    let count = if head(0x10) == 16 && head(8) <= 256 { head(8) } else { 0 };
    let mut out = Vec::new();
    for i in 0..count.min(max) {
        let (Some(a), Some(b)) = (read(arr + 0x28 + i * 16), read(arr + 0x30 + i * 16)) else { break };
        if (a | b) != 0 && !out.contains(&(a, b)) {
            out.push((a, b));
        }
    }
    out
}

/// Who is left alone, and until when.
#[derive(Default)]
pub struct Seen(std::collections::HashMap<Who, (f64, u32)>); // until when, and how many times so far

impl Seen {
    /// Whether it is time for `who`: true until `rest` is called, and again once that rest is over.
    pub fn due(&self, who: Who, now: f64) -> bool {
        self.0.get(&who).is_none_or(|(until, _)| now >= *until)
    }

    /// Leaves `who` alone from `now`: for `secs(n)` seconds the n-th time.
    pub fn rest(&mut self, who: Who, now: f64, secs: impl Fn(u32) -> f64) {
        if self.0.len() >= 1024 {
            self.0.retain(|_, (until, _)| now < *until); // those long gone
        }
        let (until, times) = self.0.entry(who).or_default();
        *times += 1;
        *until = now + secs(*times);
    }
}

/// xorshift64: enough for this, and no dependency.
pub fn next(seed: &mut u64) -> u64 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    *seed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn density_follows_level_and_clock_and_leaves_the_games_own_alone() {
        let (noon, night, downpour) = (Some((12, 0)), Some((3, 0)), by_rain(1.0, 0.4));
        assert_eq!(density(2, None, 1.0, 1.0, 1.0), None, "game's own, no clock: nothing sent");
        assert_eq!(density(2, noon, 1.0, 1.0, 1.0), None, "game's own at noon: nothing sent");
        assert_eq!(density(2, night, 1.0, 1.0, 1.0), Some(0.5), "game's own at night is thinned by the clock");
        assert_eq!(density(4, None, 1.0, 1.0, 1.0), Some(1.5));
        assert_eq!(density(4, Some((8, 0)), 1.0, 1.0, 1.0), Some(1.875), "rush hour on top");
        assert_eq!(density(0, night, 1.0, 1.0, 1.0), Some(0.25));
        assert_eq!(density(99, None, 1.0, 1.0, 1.0), Some(2.0), "a level out of range is the last");
        assert!((density(2, None, downpour, 1.0, 1.0).unwrap() - 0.4).abs() < 1e-4, "a downpour empties the pavements");
        assert_eq!(by_rain(f32::NAN, 0.4), 1.0);
        assert_eq!(by_wanted(0, 0.15), 1.0);
        assert!((by_wanted(3, 0.15) - 0.55).abs() < 1e-4 && (by_wanted(99, 0.15) - 0.25).abs() < 1e-4, "five stars at most");
        assert_eq!(by_wanted(-4, 0.15), 1.0, "nonsense counts as not wanted");
        assert_eq!(density(2, None, by_rain(0.0, 0.4), by_wanted(0, 0.15), 1.0), None, "dry and not wanted: nothing sent");
        assert!((by_rain(7.0, 0.4) - 0.4).abs() < 1e-4, "a level out of range counts as a downpour");
        assert!(glance_ms(0.5, 0) > glance_ms(6.5, 999) && (1000..=5000).contains(&glance_ms(0.0, 999)));
    }

    #[test]
    fn who_asked_for_more_never_gets_fewer_than_the_games_own_by_night_or_in_the_rain() {
        for (level, most) in LEVELS.iter().enumerate().skip(3) {
            for (h, rain) in [(3, 0.0), (12, 1.0), (3, 1.0), (23, 0.3)] {
                let m = density(level, Some((h, 0)), by_rain(rain, 0.4), 1.0, 1.0).unwrap_or(1.0);
                assert!((1.0..=*most).contains(&m), "{m} at {h} with rain {rain}");
            }
        }
        let wanted = density(4, Some((3, 0)), 1.0, by_wanted(5, 0.15), 1.0).unwrap();
        assert!((wanted - 0.25).abs() < 1e-4, "a manhunt still clears the streets: {wanted}");
    }

    #[test]
    fn slow_frames_take_only_what_was_added() {
        assert_eq!(density(4, None, 1.0, 1.0, 0.5), Some(1.25), "half of the extra fifty per cent");
        assert_eq!(density(4, None, 1.0, 1.0, 0.0), None, "down to the game's own and no further");
        assert_eq!(density(0, Some((3, 0)), 1.0, 1.0, 0.0), Some(0.25), "what is fewer than the game's own stays as it is");
    }

    #[test]
    fn the_number_of_people_moves_in_steps_and_ends_where_it_should() {
        for level in LEVELS {
            let (mut was, mut steps) = (1.0, 0);
            for i in 0..=1000 {
                let m = 1.0 + (level - 1.0) * i as f32 / 1000.0;
                let now = in_steps(was, m);
                assert!((now - m).abs() < 0.08, "never far from what it should be: {now} for {m}");
                steps += u32::from(now != was);
                was = now;
            }
            assert_eq!((was, steps as f32), (level, (level - 1.0).abs() * 8.0), "there in the end, an eighth at a time");
        }
        let mut was = 1.125;
        assert!((0..100).all(|i| { let now = in_steps(was, 1.1875 + if i % 2 == 0 { 0.015 } else { -0.015 }); std::mem::replace(&mut was, now) == now }), "swaying about the middle");
        assert_eq!((in_steps(1.0, 0.0), in_steps(0.0, 1.0)), (0.0, 1.0));
    }

    #[test]
    fn the_streets_fill_and_empty_gradually_through_the_day() {
        assert_eq!((by_clock(2, 0), by_clock(8, 30), by_clock(12, 0), by_clock(26, 0)), (0.5, 1.25, 1.0, 0.5));
        assert_eq!((by_clock(4, 30), by_clock(6, 30)), (0.625, 1.125), "halfway into the next hour, halfway there");
        let day: Vec<f32> = (0..1440).map(|m| by_clock(m / 60, m % 60)).collect();
        assert!((0..1440).all(|m| (day[m] - day[(m + 1) % 1440]).abs() < 0.005), "no jump at any minute, midnight included");
    }

    /// Runs `seconds` of frames that each last `ms`, with a hitch of `hitch` ms once a second, and returns the share left.
    fn play(p: &mut Pace, seconds: f32, ms: f32, hitch: f32, fps: f32) -> f32 {
        let (mut t, mut second, mut share) = (0.0, 0.0, 1.0);
        while t < seconds {
            let frame = if second >= 1.0 { second = 0.0; hitch } else { ms } / 1000.0;
            share = p.frame(frame, fps);
            t += frame;
            second += frame;
        }
        share
    }

    #[test]
    fn slow_frames_take_the_extra_away_and_give_it_back() {
        let mut p = Pace::default();
        assert_eq!(play(&mut p, 60.0, 31.8, 31.8, 30.0), 1.0, "a game that runs at its 30 fps keeps everything");
        assert_eq!(play(&mut p, 60.0, 31.8, 180.0, 30.0), 1.0, "a hitch every second while loading is not a slow game");
        let half = play(&mut p, 8.0, 45.0, 45.0, 30.0);
        assert!(half > 0.1 && half < 0.9, "eases off over seconds, not at once: {half}");
        assert_eq!(play(&mut p, 20.0, 45.0, 45.0, 30.0), 0.0, "22 fps for half a minute: nothing extra is left");
        let back = play(&mut p, 10.0, 31.8, 31.8, 30.0);
        assert!(back > 0.0 && back < 0.5, "comes back slower than it went: {back}");
        assert_eq!(play(&mut p, 90.0, 31.8, 31.8, 30.0), 1.0, "and is all back in the end");
        assert_eq!(play(&mut p, 60.0, 45.0, 45.0, 0.0), 1.0, "off: never eases");
    }

    #[test]
    fn what_the_game_keeps_is_held_and_then_put_back_once() {
        let mut changed = false;
        assert_eq!(keep(&mut changed, 1.0), None, "never touched: stays untouched");
        assert_eq!(keep(&mut changed, 1.5), Some(1.5));
        assert_eq!(keep(&mut changed, 1.5), Some(1.5), "again, in case a script of the game's set it back");
        assert_eq!(keep(&mut changed, 1.0), Some(1.0), "back to the game's own is sent");
        assert_eq!(keep(&mut changed, 1.0), None, "and then left alone");
    }

    #[test]
    fn drivers_get_a_character_by_temper() {
        let draws: Vec<u64> = (0..5_000).map(|i| own_number((0x4000 + i, 3))).collect(); // handles as alike as can be
        let stat = |temper: usize| {
            let all: Vec<(f32, f32)> = draws.iter().map(|r| driver(temper, 1.0, *r)).collect();
            assert!(all.iter().all(|(a, g)| (0.5..=1.0).contains(a) && (0.0..=1.0).contains(g)));
            (all.iter().map(|d| d.1).sum::<f32>() / all.len() as f32, all.iter().filter(|d| d.1 > 0.8).count())
        };
        let (calm, mixed, hot) = (stat(1), stat(2), stat(3));
        assert!(calm.0 < mixed.0 && mixed.0 < hot.0, "calm {calm:?} mixed {mixed:?} hot {hot:?}");
        assert_eq!(calm.1, 0, "no hotheads when calm");
        assert!(mixed.1 > 0 && mixed.1 < draws.len() / 5, "a few hotheads when mixed: {}", mixed.1);
        // the mood: rain calms, the night stirs, and nothing leaves 0 to 1
        assert_eq!(mood(Some(12), 0.0), 1.0);
        assert!(mood(Some(2), 0.0) > 1.0 && mood(Some(26), 0.0) > 1.0 && mood(None, 0.0) == 1.0);
        assert!((mood(Some(12), 1.0) - 0.5).abs() < 1e-4 && mood(Some(12), f32::NAN) == 1.0);
        for r in &draws {
            let (dry, wet, night) = (driver(3, 1.0, *r).1, driver(3, mood(Some(12), 1.0), *r).1, driver(3, mood(Some(2), 0.0), *r).1);
            assert!(wet < dry && night >= dry && night <= 1.0);
        }
    }

    #[test]
    fn how_many_people_notice_follows_the_level_and_the_stars() {
        // ten thousand people with handles as alike as can be
        let share = |level: usize, stars: i32| (0..10_000u64).filter(|i| notices(level, stars, nature((0x4000 + i, 3)).0)).count() / 100;
        for (level, stars, want) in [(0, 0, 0), (0, 5, 0), (1, 0, 30), (2, 0, 70), (1, 2, 60), (2, 5, 95), (2, 99, 95), (9, 0, 70)] {
            assert!(share(level, stars).abs_diff(want) <= 2, "level {level}, {stars} stars: {} in a hundred", share(level, stars));
        }
        // each at a distance of their own, from half the way to all of it, and always the same
        let reach: Vec<f32> = (0..1000).map(|i| nature((0x4000 + i, 3)).1).collect();
        assert!(reach.iter().all(|m| (3.5..=7.0).contains(m)));
        assert!(reach.iter().filter(|m| **m < 5.25).count().abs_diff(500) < 60);
        assert_eq!(nature((1, 2)), nature((1, 2)));
    }

    #[test]
    fn only_what_is_in_front_of_someone_is_seen() {
        let (me, north) = ([10.0, 10.0, 5.0], [0.0, 1.0, 0.0]);
        assert!(sees(me, north, [10.0, 14.0, 5.0]), "straight ahead");
        assert!(sees(me, north, [14.0, 10.5, 5.0]), "in the corner of the eye");
        assert!(!sees(me, north, [14.0, 9.0, 5.0]) && !sees(me, north, [10.0, 6.0, 5.0]), "behind the shoulder, and behind");
        assert!(sees(me, [-1.0, 0.0, 0.0], [6.0, 10.0, 5.0]) && !sees(me, [-1.0, 0.0, 0.0], [14.0, 10.0, 5.0]), "it turns with them");
        assert!(!sees(me, north, [10.0, 12.0, 9.0]), "a floor above");
        assert!(!sees(me, [f32::NAN; 3], [10.0, 14.0, 5.0]) && !sees(me, north, [f32::NAN; 3]), "nonsense is not seen");
    }

    #[test]
    fn handles_reads_the_array_and_refuses_nonsense() {
        let mem = |cells: Vec<(usize, u64)>| move |at: usize| cells.iter().find(|c| c.0 == at).map(|c| c.1);
        // as the title lays it out: how many are in it (+0x08, 32 bits), room for 32 (+0x0C), 16 bytes each (+0x10)
        let (arr, room) = (0x20000, 32 << 32);
        let good = mem(vec![(arr + 8, 3 | room), (arr + 0x10, 16), (arr + 0x28, 7), (arr + 0x30, 8), (arr + 0x38, 0), (arr + 0x40, 0), (arr + 0x48, 7), (arr + 0x50, 8)]);
        assert_eq!(handles(good, arr, 24), vec![(7, 8)], "empty and repeated entries are dropped");
        let crowd: Vec<(usize, u64)> = (0..64).map(|i| (arr + 0x28 + i * 8, 100 + i as u64)).chain([(arr + 8, 20 | room), (arr + 0x10, 16)]).collect();
        assert_eq!(handles(mem(crowd.clone()), arr, 24).len(), 20, "all twenty of twenty");
        assert_eq!(handles(mem(crowd), arr, 6).len(), 6, "no more than asked for");
        assert!(handles(mem(vec![(arr + 8, room), (arr + 0x10, 16), (arr + 0x28, 7), (arr + 0x30, 8)]), arr, 24).is_empty(), "nobody near: what is left in the array is old");
        assert!(handles(mem(vec![(arr + 8, 9999 | room), (arr + 0x10, 16), (arr + 0x28, 7), (arr + 0x30, 8)]), arr, 24).is_empty(), "a count out of reason");
        assert!(handles(mem(vec![(arr + 8, 1 | room), (arr + 0x10, 24), (arr + 0x28, 7), (arr + 0x30, 8)]), arr, 24).is_empty(), "entries of another size");
        assert!(handles(mem(vec![(0x10, 1), (0x18, 16), (0x30, 7), (0x38, 8)]), 8, 24).is_empty(), "not a pointer");
        assert!(handles(mem(vec![(arr + 8, 2 | room), (arr + 0x10, 16)]), arr, 24).is_empty(), "entries that cannot be read");
    }

    #[test]
    fn a_look_is_described_the_way_the_title_reads_it() {
        let d = look_at((0x1122_3344_5566_7788, 0x99AA_BBCC_DDEE_FF00), 2500);
        assert_eq!((size_of_val(&d), align_of_val(&d)), (0x80, 16));
        let at = |offset: usize| d.0[offset / 4];
        assert_eq!((at(0), at(4)), (0, 0), "neither to the side nor in front");
        assert!((0.6..0.7).contains(&f32::from_bits(at(8))), "the head, up from the middle of the body");
        assert_eq!((at(0x10), at(0x14), at(0x18), at(0x1C)), (0x5566_7788, 0x1122_3344, 0xDDEE_FF00, 0x99AA_BBCC));
        assert_eq!((at(0x20) as i32, at(0x24), at(0x2C)), (-1, 0, 2500), "no bone, no flags, and for how long");
        let limits: Vec<(usize, u32)> = (0x30..0x80).step_by(4).map(|o| (o, at(o))).filter(|l| l.1 != 0).collect();
        assert_eq!(limits, [(0x34, 1), (0x38, 1), (0x3C, 1), (0x44, 3), (0x48, 2), (0x4C, 2), (0x5C, 3), (0x60, 2), (0x64, 3), (0x68, 3)]);
    }

    #[test]
    fn seen_leaves_people_alone_for_as_long_as_asked() {
        let mut s = Seen::default();
        let who = (1, 2);
        assert!(s.due(who, 0.0) && s.due(who, 0.0), "asking alone uses nothing up");
        s.rest(who, 0.0, |n| 20.0 * f64::from(n));
        assert!(!s.due(who, 19.0) && s.due(who, 20.0) && s.due((3, 4), 0.0), "each person has a time of their own");
        s.rest(who, 20.0, |n| 20.0 * f64::from(n));
        assert!(!s.due(who, 59.0) && s.due(who, 60.0), "the second time is told apart from the first");
        // a crowd passes by for an hour: what is kept stays small, and nobody who is still at rest is forgotten
        for i in 0..20_000u64 {
            s.rest((i, 9), 60.0 + i as f64 * 0.2, |_| 25.0);
        }
        assert!(s.0.len() < 1200, "{} kept", s.0.len());
        assert!(!s.due((19_999, 9), 60.0 + 19_999.0 * 0.2 + 24.0));
    }

    #[test]
    fn hands_stay_up_while_the_gun_is_on_them_and_come_down_after() {
        let mut h = Held::new((7, 8), 200, 100.0);
        // the gun stays on them for a minute: the time is set back before it runs out, and they are never let go
        let mut again = vec![0.0];
        for i in 1..=600 {
            let t = f64::from(i) * 0.1;
            match h.step(100.0 + t, true, true, 200) {
                Next::Wait => {}
                Next::Again => again.push(t),
                Next::Free | Next::Flee => panic!("let go at gunpoint after {t} s"),
            }
        }
        assert!(again.windows(2).all(|w| w[1] - w[0] < HANDS_S - 1.0), "a gap at {again:?}");
        assert!((5..=15).contains(&again.len()), "neither too rarely nor all the time: {again:?}");
        // a slip of the aim is forgiven
        assert!(matches!(h.step(161.0, false, true, 200), Next::Wait) && matches!(h.step(161.4, true, true, 200), Next::Wait | Next::Again));
        // the gun is lowered: off they go within two seconds
        assert!(matches!(h.step(162.5, false, true, 200), Next::Wait) && matches!(h.step(163.0, false, true, 200), Next::Flee));
    }

    #[test]
    fn whoever_is_hurt_or_does_not_get_their_hands_up_is_let_go() {
        let mut h = Held::new((7, 8), 200, 0.0);
        assert!(matches!(h.step(1.0, true, true, 150), Next::Flee), "hurt, with the gun still on them");
        // the title never starts the task, or something else takes over: theirs again, and nobody makes them run
        let mut h = Held::new((7, 8), 200, 0.0);
        assert!(matches!(h.step(2.5, true, false, 200), Next::Wait) && matches!(h.step(3.5, true, false, 200), Next::Free));
        let mut h = Held::new((7, 8), 200, 0.0);
        assert!(matches!(h.step(6.0, true, true, 200), Next::Wait | Next::Again) && matches!(h.step(9.5, true, false, 200), Next::Free));
    }

    #[test]
    fn aim_and_surrender_follow_their_levels() {
        let [own, poor, good, deadly] = AIMS;
        assert_eq!(own, (1.0, 100));
        assert!(0.0 < poor.0 && poor.0 < 1.0 && 1.0 < good.0 && good.0 < deadly.0);
        assert!(0 < poor.1 && poor.1 < 100 && 100 < good.1 && good.1 < deadly.1, "slower than usual, faster, faster still");
        assert!(!yields(0, 0) && yields(1, 39) && !yields(1, 40) && yields(2, 79) && !yields(2, 80));
    }
}
