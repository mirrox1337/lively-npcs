//! The numbers, apart from the title so they can be tested.

pub const LEVEL_NAMES: [&str; 6] = ["50 %", "75 %", "Game's own", "125 %", "150 %", "200 %"];
pub const LEVELS: [f32; 6] = [0.5, 0.75, 1.0, 1.25, 1.5, 2.0];
pub const HIT_NAMES: [&str; 4] = ["Half", "Game's own", "Harder (x1.5)", "Brutal (x2)"];
pub const HITS: [f32; 4] = [0.5, 1.0, 1.5, 2.0];

/// How busy the hour is: quiet in the dead of night, thinner late and early, rush hours morning and afternoon.
pub fn by_clock(hour: u32) -> f32 {
    match hour % 24 {
        1..=4 => 0.5,
        0 | 5 | 23 => 0.75,
        7..=9 | 16..=18 => 1.25,
        _ => 1.0,
    }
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
pub fn glance_ms(dist: f32, r: u64) -> u64 {
    let near = 1.0 - (dist / NOTICE_M).clamp(0.0, 1.0);
    1000 + (near * 3000.0) as u64 + r % 1000
}

/// The multiplier to send this frame for a level, the hour (`None`: the clock does not matter) and the weather's
/// share (1.0: none), or `None` when it comes to the game's own density, so that nothing of the game's is touched.
pub fn density(level: usize, hour: Option<u32>, weather: f32) -> Option<f32> {
    let m = LEVELS[level.min(LEVELS.len() - 1)] * hour.map_or(1.0, by_clock) * weather;
    ((m - 1.0).abs() > 0.001).then_some(m)
}

/// For a value the game keeps once set: what to send now, if anything. Nothing is sent while the game's own (1.0)
/// was never changed; once changed, going back to 1.0 is sent too.
pub fn change(sent: &mut Option<f32>, want: f32) -> Option<f32> {
    if *sent == Some(want) || (sent.is_none() && want == 1.0) {
        return None;
    }
    *sent = Some(want);
    Some(want)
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

/// Whether someone `dist` metres away glances at you, for random number `r` (level 1: three in ten, 2: seven in ten).
/// Each wanted star adds fifteen in a hundred, up to 95: a wanted face draws eyes. Off stays off.
pub fn notices(level: usize, stars: i32, dist: f32, r: u64) -> bool {
    let chance = [0, 30, 70][level.min(2)];
    let chance = if chance == 0 { 0 } else { (chance + 15 * stars.clamp(0, 5) as u64).min(95) };
    dist <= NOTICE_M && r % 100 < chance
}

pub const AIM_NAMES: [&str; 4] = ["Game's own", "Poor shots", "Good shots", "Deadly"];
pub const YIELD_NAMES: [&str; 3] = ["Game's own", "Some give up", "Most give up"];

/// How well someone fighting you shoots, for random number `r`: (accuracy 0 to 100, shoot rate 0 to 100).
/// None leaves them as the game made them. No two are quite alike.
pub fn aim(level: usize, r: u64) -> Option<(i32, i32)> {
    let (accuracy, rate) = [(0, 0), (8, 35), (45, 75), (75, 95)][level.min(3)];
    (level > 0).then(|| (accuracy + (r % 11) as i32, rate + ((r >> 8) % 6) as i32))
}

/// Whether someone you aim a gun at puts their hands up (level 1: four in ten, 2: eight in ten); the rest do as the game has them.
pub fn yields(level: usize, r: u64) -> bool {
    r % 100 < [0, 40, 80][level.min(2)]
}

/// The entity handles in the title's managed array at `arr` (as `GET_PED_NEARBY_PEDS` leaves it: a count at +0x10,
/// two cells per entity from +0x28), at most `max`. Empty when the array or its count cannot be believed.
pub fn handles(read: impl Fn(usize) -> Option<u64>, arr: usize, max: usize) -> Vec<(u64, u64)> {
    let count = if arr < 0x10000 { None } else { read(arr + 0x10) }.filter(|c| *c <= 256).unwrap_or(0) as usize;
    let mut out = Vec::new();
    for i in 0..count.min(max) {
        let (Some(a), Some(b)) = (read(arr + 0x28 + i * 16), read(arr + 0x30 + i * 16)) else { break };
        if (a | b) != 0 && !out.contains(&(a, b)) {
            out.push((a, b));
        }
    }
    out
}

/// Who was already dealt with, and when: `due` is true the first time, and again once `after` seconds have passed.
#[derive(Default)]
pub struct Seen(std::collections::HashMap<(u64, u64), f64>);

impl Seen {
    pub fn due(&mut self, who: (u64, u64), now: f64, after: f64) -> bool {
        if self.0.len() > 512 {
            self.0.retain(|_, at| now - *at < after.min(120.0)); // the handles of people long gone
        }
        match self.0.get(&who) {
            Some(at) if now - *at < after => false,
            _ => {
                self.0.insert(who, now);
                true
            }
        }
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
        assert_eq!(density(2, None, 1.0), None, "game's own, no clock: nothing sent");
        assert_eq!(density(2, Some(12), 1.0), None, "game's own at noon: nothing sent");
        assert_eq!(density(2, Some(3), 1.0), Some(0.5), "game's own at night is thinned by the clock");
        assert_eq!(density(4, None, 1.0), Some(1.5));
        assert_eq!(density(4, Some(8), 1.0), Some(1.875), "rush hour on top");
        assert_eq!(density(0, Some(3), 1.0), Some(0.25));
        assert_eq!(density(99, None, 1.0), Some(2.0), "a level out of range is the last");
        assert_eq!(by_clock(27), by_clock(3));
        assert!((density(4, None, by_rain(1.0, 0.4)).unwrap() - 0.6).abs() < 1e-4, "a downpour empties the pavements");
        assert_eq!(density(2, None, by_rain(0.0, 0.4)), None, "dry: nothing sent");
        assert_eq!(by_rain(f32::NAN, 0.4), 1.0);
        assert_eq!(by_wanted(0, 0.15), 1.0);
        assert!((by_wanted(3, 0.15) - 0.55).abs() < 1e-4 && (by_wanted(99, 0.15) - 0.25).abs() < 1e-4, "five stars at most");
        assert_eq!(by_wanted(-4, 0.15), 1.0, "nonsense counts as not wanted");
        assert_eq!(density(2, None, by_rain(0.0, 0.4) * by_wanted(0, 0.15)), None, "dry and not wanted: nothing sent");
        assert!((by_rain(7.0, 0.4) - 0.4).abs() < 1e-4, "a level out of range counts as a downpour");
        assert!(glance_ms(0.5, 0) > glance_ms(6.5, 999) && (1000..=5000).contains(&glance_ms(0.0, 999)));
    }

    #[test]
    fn change_sends_once_and_restores() {
        let mut sent = None;
        assert_eq!(change(&mut sent, 1.0), None, "never touched: stays untouched");
        assert_eq!(change(&mut sent, 1.5), Some(1.5));
        assert_eq!(change(&mut sent, 1.5), None, "not again");
        assert_eq!(change(&mut sent, 1.0), Some(1.0), "back to the game's own is sent");
        assert_eq!(change(&mut sent, 1.0), None);
    }

    #[test]
    fn drivers_get_a_character_by_temper() {
        let mut seed = 0xDEAD_BEEF_1234_5678u64;
        let draws: Vec<u64> = (0..5_000).map(|_| next(&mut seed)).collect();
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
    fn people_notice_only_close_by_and_by_the_level() {
        assert!(!notices(0, 0, 1.0, 0), "off");
        assert!(notices(1, 0, 6.9, 29) && !notices(1, 0, 6.9, 30) && notices(2, 0, 6.9, 69));
        assert!(!notices(2, 0, 7.1, 0), "too far");
        assert!(notices(1, 2, 1.0, 59) && !notices(1, 2, 1.0, 60), "two stars: sixty in a hundred");
        assert!(notices(2, 5, 1.0, 94) && !notices(2, 5, 1.0, 95) && !notices(2, 99, 1.0, 95), "never everyone");
        assert!(!notices(0, 5, 1.0, 0), "off stays off");
    }

    #[test]
    fn handles_reads_the_array_and_refuses_nonsense() {
        let mem = |cells: Vec<(usize, u64)>| move |at: usize| cells.iter().find(|c| c.0 == at).map(|c| c.1);
        let arr = 0x20000;
        let good = mem(vec![(arr + 0x10, 3), (arr + 0x28, 7), (arr + 0x30, 8), (arr + 0x38, 0), (arr + 0x40, 0), (arr + 0x48, 7), (arr + 0x50, 8)]);
        assert_eq!(handles(good, arr, 24), vec![(7, 8)], "empty and repeated entries are dropped");
        assert!(handles(mem(vec![(arr + 0x10, 9999)]), arr, 24).is_empty(), "a count out of reason");
        assert!(handles(mem(vec![(0x18, 1)]), 8, 24).is_empty(), "not a pointer");
        assert!(handles(mem(vec![(arr + 0x10, 2)]), arr, 24).is_empty(), "entries that cannot be read");
    }

    #[test]
    fn seen_is_due_once_and_again_later() {
        let mut s = Seen::default();
        assert!(s.due((1, 2), 0.0, 20.0));
        assert!(!s.due((1, 2), 19.0, 20.0));
        assert!(s.due((1, 2), 21.0, 20.0));
        assert!(s.due((3, 4), 21.0, 20.0));
    }

    #[test]
    fn aim_and_surrender_follow_their_levels() {
        assert_eq!(aim(0, 12345), None, "the game's own is left alone");
        for r in [0u64, 10, 0xFFFF, 987_654_321] {
            let (poor, good, deadly) = (aim(1, r).unwrap(), aim(2, r).unwrap(), aim(3, r).unwrap());
            assert!(poor.0 < good.0 && good.0 < deadly.0 && poor.1 < good.1 && good.1 < deadly.1);
            assert!([poor, good, deadly].iter().all(|a| (0..=100).contains(&a.0) && (0..=100).contains(&a.1)));
        }
        assert!(!yields(0, 0) && yields(1, 39) && !yields(1, 40) && yields(2, 79) && !yields(2, 80));
    }
}
