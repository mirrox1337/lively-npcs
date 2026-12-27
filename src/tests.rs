//! The whole mod on a made-up street: `tick` runs as in the game, a test decides what the title answers, and every call
//! is kept with its cells. This shows what the mod does, not what the title makes of it.

use std::cell::RefCell;
use std::collections::HashMap;

use pengvin_mod::config::{ConfigBoolFn, ConfigChoiceFn};
use pengvin_mod::hooks::GuardedFn;
use pengvin_mod::{ABI_VERSION, HostApi, Utf8};

use super::*;

type Pair = [u64; 2]; // an entity's two cells
const NOBODY: Pair = [0, 0];
const ME: Pair = [0x10, 0xA];
const PARTNER: Pair = [0x11, 0xA];
const FRAME: f64 = 1.0 / 30.0;
const BASE: usize = 0x7000_0000_0000; // where the made-up title lies in memory
const ONE: u64 = 0x3F80_0000; // 1.0
const NO_LOOK: u64 = 0x8698_9176;

/// The plain questions: the cells each takes (by the title's own handlers; an entity is two), and the answer about an
/// ordinary passer-by at noon.
const QUESTIONS: [(u64, usize, u64); 19] = [
    (GET_PAUSE_STATE_FLAGS, 0, 0), (GET_CLOCK_HOURS, 0, 12), (GET_CLOCK_MINUTES, 0, 0), (GET_RAIN_LEVEL, 0, 0),
    (GET_PLAYER_INDEX, 0, 0), (IS_CUTSCENE_PLAYING, 0, 0), (GET_PLAYER_WANTED_LEVEL, 2, 0), (IS_ENTITY_A_PED, 2, 1),
    (IS_PED_HUMAN, 2, 1), (GET_ENTITY_POPULATION_TYPE, 2, 5), (IS_PED_A_PLAYER, 2, 0), (IS_ENTITY_DEAD, 2, 0),
    (IS_PED_RAGDOLL, 2, 0), (IS_PED_A_COP, 2, 0), (GET_ENTITY_HEALTH, 2, 200), (GET_DAMAGE_TO_PLAYER, 2, ONE),
    (IS_PED_IN_COMBAT, 4, 0), (HAS_CLEAR_LOS_TO_ENTITY, 6, 1), (IS_PED_IN_ANY_VEHICLE, 5, 0),
];

/// The orders the mod may give, and the cells each takes. A call that is in neither list fails the test: see `run_at`.
const ORDERS: [(u64, usize); 17] = [
    (SET_PED_DENSITY, 1), (SET_RANDOM_VEHICLE_DENSITY, 1), (SET_PARKED_VEHICLE_DENSITY, 1), (SET_VEHICLE_DENSITY_CAP, 1),
    (SET_MELEE_DAMAGE, 1), (SET_CREATE_RANDOM_COPS, 1), (SET_DRIVER_ABILITY, 3), (SET_DRIVER_AGGRESSIVENESS, 3),
    (SET_TEMPORARY_ACCURACY, 4), (SET_TEMPORARY_SHOOT_RATE, 4), (SET_DAMAGE_TO_PLAYER, 3), (SET_BLOCKING_OF_EVENTS, 3),
    (SET_PED_KEEP_TASK, 3), (TASK_HANDS_UP, 7), (UPDATE_HANDS_UP_DURATION, 3), (TASK_FLEE_PED, 6), (TASK_LOOK_AT_ENTITY, 7),
];

#[derive(Clone, Debug)]
struct Call { at: f64, hash: u64, cells: Vec<u64>, order: bool, target: Vec<u32> }

#[derive(Default)]
struct Street {
    clock: f64,
    frame: u32,
    people: Vec<(Pair, [f32; 3])>, // those near the player, who stands at 0, 0, 0
    turned: Vec<Pair>, // those of them with their back to the player; the others face him or her
    cars: Vec<(Pair, Vec<Pair>)>, // each with the people in it, the driver first; the title lists only those on foot
    answers: HashMap<(u64, Pair), u64>, // where they differ from QUESTIONS
    aimed: Pair, // free aim
    locked: Pair, // the controller's lock-on
    busy: Vec<Pair>, // those the title does not get to put their hands up
    hands: HashMap<Pair, f64>, // whose hands are up, and until when
    looks: HashMap<Pair, f64>, // who looks at somebody, and until when
    blocked: Vec<Pair>, // who does not react to anything
    for_now: HashMap<(u64, Pair), (u64, f64)>, // how well and how fast someone shoots for a while, and until when
    asked: Option<f32>, // how many people a script of the game's wants, frame after frame, before the mod's turn
    people_now: f32, // the title's own number for this frame: 1.0 unless someone has asked
    caps: [f32; 2], // the most traffic and the most parked vehicles; one native sets both, another only the second
    lacks: Option<u64>, // a native this title does not have, or that the host no longer calls because it faulted
    faults: u32, // how many of the next guarded steps end in a fault
    faulted: bool,
    list: Vec<u64>, // the title's own arrays of the people and the vehicles nearby
    cars_list: Vec<u64>,
    settings: Vec<(String, u32)>,
    calls: Vec<Call>,
    log: Vec<String>,
}

// natives and memory get no context from the host's table, so the street belongs to the thread: each test has its own
thread_local!(static STREET: RefCell<Street> = RefCell::default());
fn street<R>(f: impl FnOnce(&mut Street) -> R) -> R { STREET.with_borrow_mut(f) }

/// An array as the title leaves it: how many and room for 32, 16 bytes each, and the entries from +0x28.
fn array(of: impl Iterator<Item = Pair>) -> Vec<u64> {
    let cells: Vec<u64> = of.flatten().collect();
    [0, (cells.len() / 2) as u64 | 32 << 32, 16, 0, 0].into_iter().chain(cells).collect()
}

// SAFETY, for all of the title's side below: the mod lends what its pointers and lengths say, for the call only.
unsafe extern "C" fn invoke(hash: u64, args: *const u64, n: usize, out: *mut u64, cap: usize) -> bool {
    let cells = if n == 0 { Vec::new() } else { unsafe { std::slice::from_raw_parts(args, n) }.to_vec() };
    let who = cells.first_chunk().copied().unwrap_or(NOBODY);
    if street(|s| s.lacks == Some(hash)) {
        return false;
    }
    street(|s| {
        let mut target = Vec::new();
        let (now, seconds) = (s.clock, |ms: u64| f64::from(ms as i32) / 1000.0);
        // what the title does when it is told to
        match (hash, &cells[..]) {
            (SET_PED_DENSITY, &[v]) => s.people_now = f32::from_bits(v as u32),
            (SET_VEHICLE_DENSITY_CAP, &[v]) => s.caps = [f32::from_bits(v as u32); 2],
            (SET_DAMAGE_TO_PLAYER, &[_, _, v]) => drop(s.answers.insert((GET_DAMAGE_TO_PLAYER, who), v)),
            (SET_TEMPORARY_ACCURACY | SET_TEMPORARY_SHOOT_RATE, &[_, _, v, ms]) => drop(s.for_now.insert((hash, who), (v, now + seconds(ms)))),
            (SET_BLOCKING_OF_EVENTS, &[_, _, on]) => {
                s.blocked.retain(|b| *b != who);
                if on != 0 { s.blocked.push(who) }
            }
            (TASK_HANDS_UP, &[_, _, ms, ..]) if !s.busy.contains(&who) => drop(s.hands.insert(who, now + seconds(ms))),
            // the time that is left, of a task that runs
            (UPDATE_HANDS_UP_DURATION, &[_, _, ms]) => if let Some(until) = s.hands.get_mut(&who) && *until > now { *until = now + seconds(ms) },
            // someone who reacts to nothing hardly gets away
            (TASK_FLEE_PED, _) if !s.blocked.contains(&who) => drop(s.hands.remove(&who)),
            (TASK_LOOK_AT_ENTITY, &[_, _, at, ..]) if at != 0 && at % 16 == 0 && n == 7 => {
                target = unsafe { std::slice::from_raw_parts(at as *const u32, 32) }.to_vec();
                s.looks.insert(who, now + seconds(target[11].into()));
            }
            _ => {}
        }
        let answer = match (hash, &cells[..]) {
            (PLAYER_PED_ID, []) => Some(ME),
            (GET_SECONDARY_PLAYER_PED, []) => Some(PARTNER),
            (GET_ENTITY_COORDS, [_, _, _]) => {
                let at = s.people.iter().find(|p| p.0 == who).map_or([0.0; 3], |p| p.1);
                let [x, y, z] = at.map(|v| u64::from(v.to_bits()));
                Some([x | y << 32, z])
            }
            (GET_ENTITY_FORWARD_VECTOR, [_, _]) => {
                let at = s.people.iter().find(|p| p.0 == who).map_or([0.0, 1.0, 0.0], |p| p.1);
                let far = (at[0] * at[0] + at[1] * at[1]).sqrt() * if s.turned.contains(&who) { 1.0 } else { -1.0 };
                Some([u64::from((at[0] / far).to_bits()) | u64::from((at[1] / far).to_bits()) << 32, 0])
            }
            (GET_BLOCKING_OF_EVENTS, [_, _]) => Some([u64::from(s.blocked.contains(&who)), 0]),
            // what is in the hand (1: a knife or the like, 4: a gun), and whether that is of a kind asked about
            (IS_PED_ARMED, [_, _, kinds]) => Some([u64::from(s.answers.get(&(hash, who)).unwrap_or(&0) & kinds != 0), 0]),
            (IS_PED_IN_ANY_VEHICLE, [_, _, _, _, _]) if s.cars.iter().any(|c| c.1.contains(&who)) => Some([1, 0]),
            (GET_VEHICLE_PED_IS_USING, [_, _, _]) => Some(s.cars.iter().find(|c| c.1.contains(&who)).map_or(NOBODY, |c| c.0)),
            // seats are counted from the driver's, which is -1
            (GET_PED_IN_VEHICLE_SEAT, [_, _, seat]) => {
                let seat = (*seat as u32).wrapping_add(1) as usize;
                Some(s.cars.iter().find(|c| c.0 == who).and_then(|c| c.1.get(seat)).copied().unwrap_or(NOBODY))
            }
            // the title stores through out pointers aligned, so one that is not is no question it takes
            (GET_ENTITY_PLAYER_IS_FREE_AIMING_AT | GET_PLAYER_TARGET_ENTITY, &[_, to]) if to % 16 == 0 => {
                let at = if hash == GET_PLAYER_TARGET_ENTITY { s.locked } else { s.aimed };
                if at != NOBODY { unsafe { (to as *mut Pair).write(at) } }
                Some([u64::from(at != NOBODY), 0])
            }
            (GET_PED_NEARBY_PEDS, &[_, _, to, 0xFFFF_FFFF]) if to % 16 == 0 => {
                s.list = array(s.people.iter().map(|p| p.0).filter(|p| !s.cars.iter().any(|c| c.1.contains(p))));
                unsafe { (to as *mut u64).write(s.list.as_ptr() as u64) };
                Some(NOBODY)
            }
            (GET_PED_NEARBY_VEHICLES, &[_, _, to]) if to % 16 == 0 => {
                s.cars_list = array(s.cars.iter().map(|c| c.0));
                unsafe { (to as *mut u64).write(s.cars_list.as_ptr() as u64) };
                Some(NOBODY)
            }
            // 97: hands up; 106: the game's own way of giving up at gunpoint; 7: no such task
            (GET_SCRIPT_TASK_STATUS, [_, _, 97, 0]) => Some([if s.hands.get(&who).is_some_and(|until| *until > now) { 1 } else { 7 }, 0]),
            (GET_SCRIPT_TASK_STATUS, [_, _, 106, 0]) => Some([*s.answers.get(&(hash, who)).unwrap_or(&7), 0]),
            (GET_LOOK_AT_STATE, [_, _]) => Some([if s.looks.get(&who).is_some_and(|until| *until > now) { LOOKING as u64 } else { NO_LOOK }, 0]),
            _ => QUESTIONS.iter().find(|q| (q.0, q.1) == (hash, n)).map(|q| [*s.answers.get(&(hash, who)).unwrap_or(&q.2), 0]),
        };
        for (i, cell) in answer.unwrap_or(NOBODY).into_iter().enumerate().take(cap) {
            unsafe { out.add(i).write(cell) };
        }
        s.calls.push(Call { at: now, hash, cells, order: answer.is_none(), target });
    });
    true
}
unsafe extern "C" fn read(at: usize, out: *mut u8, len: usize) -> bool {
    street(|s| {
        let own = [(PEOPLE_NOW, s.people_now), (TRAFFIC_CAP, s.caps[0]), (PARKED_CAP, s.caps[1])].map(|(at, v)| (BASE + at, v.to_le_bytes()));
        let lists = [&s.list, &s.cars_list].map(|l| l.as_ptr_range()).map(|r| r.start as usize..r.end as usize);
        let from = match own.iter().find(|v| v.0 == at && len == 4) {
            Some(v) => v.1.as_ptr(),
            None if lists.iter().any(|r| at >= r.start && at + len <= r.end) => at as *const u8,
            None => return false,
        };
        unsafe { std::ptr::copy_nonoverlapping(from, out, len) };
        true
    })
}
unsafe extern "C" fn run_guarded(_: usize, f: GuardedFn, arg: usize, _: *mut u32, _: *mut usize) -> bool {
    let fault = street(|s| { let now = s.faults > 0; s.faults -= u32::from(now); s.faulted |= now; now });
    if !fault { unsafe { f(arg) } }
    !fault
}
unsafe extern "C" fn log(_: usize, _: u8, line: Utf8) {
    let line = unsafe { line.text(4096) }.unwrap().to_owned();
    street(|s| s.log.push(line));
}
fn setting(key: Utf8, value: u32) -> u32 {
    let key = unsafe { key.text(128) }.unwrap().to_owned();
    street(|s| { s.settings.push((key, value)); s.settings.len() as u32 })
}
unsafe extern "C" fn a_bool(_: usize, key: Utf8, _: Utf8, _: Utf8, on: bool, _: Option<ConfigBoolFn>, _: usize) -> u32 { setting(key, on.into()) }
#[rustfmt::skip]
unsafe extern "C" fn a_choice(_: usize, key: Utf8, _: Utf8, _: Utf8, _: *const Utf8, _: usize, i: u32, _: Option<ConfigChoiceFn>, _: usize) -> u32 { setting(key, i) }
extern "C" fn get(_: usize, id: u32) -> u32 { street(|s| s.settings[id as usize - 1].1) }
extern "C" fn get_bool(_: usize, id: u32) -> bool { get(0, id) != 0 }
extern "C" fn exists(_: u64) -> bool { true }
extern "C" fn on_script_thread() -> bool { true }
extern "C" fn missing() { panic!("the mod called a host function that these tests do not have") }

/// The mod as the host starts it, on an empty street, with these settings changed. The player has a gun in the hand.
fn start(settings: &[(&str, u32)]) -> Npcs { start_on(BUILD, settings) }
fn start_on(build: u32, settings: &[(&str, u32)]) -> Npcs {
    // SAFETY: the table holds numbers and functions only; `missing` is in every slot that is not filled here.
    let mut api: HostApi = unsafe { std::mem::transmute([missing as extern "C" fn(); size_of::<HostApi>() / 8]) };
    (api.abi_version, api.size, api.log, api.title_base, api.title_timestamp) = (ABI_VERSION, size_of::<HostApi>() as u32, log, BASE, build);
    (api.config.register_bool, api.config.register_choice) = (a_bool, a_choice);
    (api.config.get_bool, api.config.get_choice) = (get_bool, get);
    (api.natives.exists, api.natives.invoke, api.natives.on_script_thread) = (exists, invoke, on_script_thread);
    (api.memory.read, api.memory_ext.run_guarded) = (read, run_guarded);
    // SAFETY: a whole table, never freed.
    let host = unsafe { Host::from_raw(Box::leak(Box::new(api))) }.unwrap();
    STREET.set(Street { caps: [1.0; 2], ..Street::default() });
    let npcs = Npcs::init(host).unwrap();
    npcs.register(host).unwrap();
    npcs.state.lock().unwrap().seed = 0x1234_5678_9ABC_DF25; // the same draws every time, and the first ones low: whoever may give up does
    answer(IS_PED_ARMED, ME, 4);
    settings.iter().for_each(|(key, value)| set(key, *value));
    npcs
}
fn set(key: &str, value: u32) { street(|s| s.settings.iter_mut().find(|x| x.0 == key).unwrap().1 = value) }
fn person(who: Pair, at: [f32; 3]) { street(|s| s.people.push((who, at))) }
fn answer(hash: u64, who: Pair, value: u64) { street(|s| s.answers.insert((hash, who), value)); }
fn aim_at(who: Pair) { street(|s| s.aimed = who) }
fn next_frame(seconds: f64, frames: u32) -> u32 {
    street(|s| {
        s.clock += seconds;
        s.frame += frames;
        s.people_now = s.asked.unwrap_or(1.0);
        s.frame
    })
}
fn run(npcs: &Npcs, seconds: f64) { run_at(npcs, seconds, FRAME) }
fn run_at(npcs: &Npcs, seconds: f64, frame: f64) {
    for _ in 0..(seconds / frame).round() as u32 {
        let n = next_frame(frame, 1);
        npcs.tick(n, frame, true);
    }
    street(|s| {
        // a panic in the scan is caught, which would leave a quiet street instead of a failed test
        assert_eq!(s.log.iter().any(|l| l.contains("faulted")), s.faulted, "{:?}", s.log);
        let strange = s.calls.iter().find(|c| c.order && !ORDERS.contains(&(c.hash, c.cells.len())));
        assert!(strange.is_none(), "a native the tests do not know, or not the cells it takes: {strange:x?}");
    });
}
/// The number this native was given in the latest frame, if it was called at all.
fn sent(hash: u64) -> Option<f32> {
    street(|s| s.calls.iter().rev().take_while(|c| c.at == s.clock).find(|c| c.hash == hash).map(|c| f32::from_bits(c.cells[0] as u32)))
}
/// Every number this native has been given so far.
fn all_sent(hash: u64) -> Vec<f32> { street(|s| s.calls.iter().filter(|c| c.hash == hash).map(|c| f32::from_bits(c.cells[0] as u32)).collect()) }
/// The calls so far with this person anywhere in them.
fn about(who: Pair) -> Vec<Call> { street(|s| s.calls.iter().filter(|c| c.cells.windows(2).any(|w| w == who)).cloned().collect()) }
/// What was done to this person so far.
fn orders(who: Pair) -> Vec<Call> { about(who).into_iter().filter(|c| c.order && c.cells[..2] == who).collect() }
fn done_to(who: Pair) -> Vec<u64> { orders(who).iter().map(|c| c.hash).collect() }
fn blocked() -> Vec<Pair> { street(|s| s.blocked.clone()) }
fn caps() -> [f32; 2] { street(|s| s.caps) }
/// How someone shoots now: what multiplies how often they hit, how fast they fire (100: as usual), and what multiplies
/// how much it hurts.
fn shoots(who: Pair) -> (f32, u64, f32) {
    street(|s| {
        let now = |hash: u64, usual: u64| s.for_now.get(&(hash, who)).filter(|v| v.1 > s.clock).map_or(usual, |v| v.0);
        let hurts = *s.answers.get(&(GET_DAMAGE_TO_PLAYER, who)).unwrap_or(&ONE);
        (f32::from_bits(now(SET_TEMPORARY_ACCURACY, ONE) as u32), now(SET_TEMPORARY_SHOOT_RATE, 100), f32::from_bits(hurts as u32))
    })
}
fn forget() { street(|s| s.calls.clear()) }

const EVERYTHING: [(&str, u32); 5] = [("notice", 2), ("temper", 3), ("aim", 3), ("yield", 2), ("gun", 3)];
const WALKER: Pair = [0x4E, 0xB]; // these two notice others, and from almost seven metres: see `logic::nature`
const DRIVER: Pair = [0x55, 0xB];
const CAR: Pair = [0x90, 0xC];
const FIGHTER: Pair = [0x22, 0xB];
const HELD: Pair = [0x23, 0xB]; // at gunpoint
const EVERYONE: [Pair; 4] = [WALKER, DRIVER, FIGHTER, HELD];
const LET_GO: [u64; 3] = [SET_BLOCKING_OF_EVENTS, SET_PED_KEEP_TASK, TASK_FLEE_PED];

/// One person for each thing the mod does to people, all three metres away, and the other lead among them.
fn crowd() {
    for who in [WALKER, DRIVER, FIGHTER, HELD, PARTNER] {
        person(who, [1.0, 2.0, 2.0]);
    }
    street(|s| s.cars.push((CAR, vec![DRIVER])));
    attacks(FIGHTER, 4);
    aim_at(HELD);
}
/// Has someone fight the player, with this in the hand: see IS_PED_ARMED.
fn attacks(who: Pair, hand: u64) {
    answer(IS_PED_IN_COMBAT, who, 1);
    answer(IS_PED_ARMED, who, hand);
}

#[test]
fn someone_who_stays_close_by_looks_ever_more_seldom() {
    let npcs = start(&EVERYTHING);
    person(WALKER, [1.0, 2.0, 2.0]);
    person(DRIVER, [4.0, 5.5, 1.0]); // on foot today, and just under seven metres away
    person(HELD, [4.5, 5.5, 1.0]); // on foot and out of reach
    run(&npcs, 600.0);
    for who in [WALKER, DRIVER] {
        let glances = orders(who);
        let gaps: Vec<f64> = glances.windows(2).map(|g| g[1].at - g[0].at).collect();
        assert!(glances[0].at < 2.0 && gaps[0] >= 25.0 && gaps[0] < 26.1, "{gaps:?}");
        assert!(gaps.len() >= 4 && gaps.windows(2).all(|g| g[1] > g[0] + 20.0), "{gaps:?}");
        for g in &glances {
            // the target described in memory, the title's own limits (0), and priority 31
            assert_eq!((g.hash, g.cells[3..].to_vec()), (TASK_LOOK_AT_ENTITY, vec![0, 31, 0, 0]));
            assert_eq!(g.target[4..8], [ME[0] as u32, 0, ME[1] as u32, 0], "at the player");
            assert!((1000..=5000).contains(&g.target[11]), "for a moment");
        }
    }
    assert_eq!(orders(HELD).len(), 0);
}

#[test]
fn a_crowd_does_not_turn_its_heads_all_at_once() {
    let npcs = start(&[("notice", 2)]);
    let crowd: Vec<Pair> = (0..20).map(|i| [0x200 + i, 0xB]).collect();
    for (i, who) in crowd.iter().enumerate() {
        person(*who, [1.0 + 0.1 * i as f32, 1.5, 0.0]);
    }
    run(&npcs, 20.0);
    let mut at: Vec<f64> = crowd.iter().flat_map(|who| orders(*who)).map(|c| c.at).collect();
    at.sort_by(f64::total_cmp);
    assert!((10..=18).contains(&at.len()), "seven in ten of the twenty: {}", at.len());
    assert!(crowd[16..].iter().any(|who| !orders(*who).is_empty()), "the last ones on the list count too");
    assert!(at.windows(2).all(|w| w[1] - w[0] > 0.4), "{at:?}");
}

#[test]
fn nobody_looks_through_a_wall_or_while_they_lie_on_the_ground() {
    for (what, hash, value) in [("a wall", HAS_CLEAR_LOS_TO_ENTITY, 0), ("shot down", GET_ENTITY_HEALTH, 8), ("falling", IS_PED_RAGDOLL, 1)] {
        let npcs = start(&[("notice", 2)]);
        person(WALKER, [1.0, 2.0, 0.0]);
        answer(hash, WALKER, value);
        run(&npcs, 30.0);
        assert_eq!(orders(WALKER).len(), 0, "{what}");
        street(|s| s.answers.remove(&(hash, WALKER)));
        run(&npcs, 1.0);
        assert_eq!(orders(WALKER).len(), 1, "{what}: and does once that is over");
    }
}

#[test]
fn people_who_are_not_of_the_street_are_left_alone() {
    for (what, hash, value) in [
        ("a passer-by", IS_PED_HUMAN, 1), // who is not: this shows the crowd below would be dealt with
        ("gone", GET_ENTITY_POPULATION_TYPE, 0),
        ("a permanent character", GET_ENTITY_POPULATION_TYPE, 6),
        ("a story character", GET_ENTITY_POPULATION_TYPE, 7),
        ("someone a script brought", GET_ENTITY_POPULATION_TYPE, 8),
        ("dead", IS_ENTITY_DEAD, 1),
        ("an animal", IS_PED_HUMAN, 0),
        ("a player", IS_PED_A_PLAYER, 1),
    ] {
        let npcs = start(&EVERYTHING);
        crowd();
        for who in EVERYONE {
            answer(hash, who, value);
        }
        run(&npcs, 120.0);
        for who in EVERYONE {
            assert_eq!(orders(who).is_empty(), what != "a passer-by", "{what}: {:x?}", orders(who));
        }
        assert_eq!(about(PARTNER).iter().filter(|c| c.order).count(), 0, "nothing is done to the other lead");
    }
}

#[test]
fn a_cutscene_directs_its_own_people_and_streets() {
    let npcs = start(&EVERYTHING);
    crowd();
    answer(IS_CUTSCENE_PLAYING, NOBODY, 1);
    run(&npcs, 120.0);
    for who in EVERYONE {
        assert_eq!(about(who).len(), 0, "{:x?}", about(who));
    }
    assert_eq!([SET_PED_DENSITY, SET_RANDOM_VEHICLE_DENSITY].map(sent), [None; 2]);
    answer(IS_CUTSCENE_PLAYING, NOBODY, 0);
    run(&npcs, 120.0);
    for who in EVERYONE {
        assert_ne!(orders(who).len(), 0, "{who:x?} is dealt with once the scene is over");
    }
    assert_eq!(sent(SET_PED_DENSITY), Some(1.5));
}

#[test]
fn nothing_goes_on_in_the_pause_menu() {
    let npcs = start(&EVERYTHING);
    crowd();
    run(&npcs, 10.0);
    answer(GET_PAUSE_STATE_FLAGS, NOBODY, 2);
    forget();
    run(&npcs, 300.0);
    street(|s| assert!(s.calls.iter().all(|c| c.hash == GET_PAUSE_STATE_FLAGS), "{:x?}", s.calls.iter().find(|c| c.hash != GET_PAUSE_STATE_FLAGS)));
    street(|s| s.hands.values_mut().for_each(|until| *until += 300.0)); // the title's own time stood still
    answer(GET_PAUSE_STATE_FLAGS, NOBODY, 0);
    run(&npcs, 5.0);
    assert_eq!(blocked(), [HELD], "whoever was held is still held");
    assert!(!done_to(HELD).contains(&TASK_FLEE_PED));
}

#[test]
fn someone_who_comes_walking_from_afar_notices_the_player_when_they_pass() {
    let npcs = start(&[("notice", 2)]);
    let mut looked = 0;
    for i in 0..40 {
        let who = [0x100 + i, 0xB];
        for step in 0..40u8 {
            street(|s| s.people = vec![(who, [1.5, 28.0 - 0.7 * f32::from(step), 0.0])]); // 28 metres in twenty seconds
            run(&npcs, 0.5);
        }
        looked += usize::from(!orders(who).is_empty());
    }
    assert!((22..=34).contains(&looked), "seven in ten should look: {looked} of 40 did");
}

#[test]
fn someone_with_their_back_turned_does_not_look() {
    let npcs = start(&[("notice", 2)]);
    person(WALKER, [1.0, 2.0, 0.0]);
    street(|s| s.turned.push(WALKER));
    run(&npcs, 60.0);
    assert_eq!(orders(WALKER).len(), 0);
    street(|s| s.turned.clear());
    run(&npcs, 1.0);
    assert_eq!(orders(WALKER).len(), 1, "and does once they turn round: the time with their back to you used nothing up");
}

#[test]
fn slow_frames_take_the_extra_people_away_and_good_ones_bring_them_back() {
    let npcs = start(&[("people", 4), ("traffic", 0), ("parked", 3), ("frames", 2)]); // half as many people again, half the traffic, 30 fps
    let streets = || [SET_PED_DENSITY, SET_RANDOM_VEHICLE_DENSITY, SET_PARKED_VEHICLE_DENSITY].map(sent);
    run(&npcs, 5.0);
    assert_eq!(streets(), [Some(1.5), Some(0.5), Some(1.25)]);
    forget();
    run_at(&npcs, 30.0, 1.0 / 22.0);
    assert_eq!(streets(), [None, Some(0.5), None], "the extra people are gone; what is fewer than the game's own stays");
    let mut steps = all_sent(SET_PED_DENSITY);
    steps.dedup();
    assert!((3..=5).contains(&steps.len()), "neither all at once nor with a new draw for every group each time: {steps:?}");
    run(&npcs, 90.0);
    assert_eq!(streets(), [Some(1.5), Some(0.5), Some(1.25)]);
    set("traffic", 4);
    run_at(&npcs, 30.0, 1.0 / 22.0);
    assert_eq!(streets(), [None; 3]);
    let npcs = start(&[("people", 4), ("frames", 0)]);
    run_at(&npcs, 60.0, 1.0 / 22.0);
    assert_eq!(sent(SET_PED_DENSITY), Some(1.5), "off: slow frames change nothing");
}

#[test]
fn frames_that_pass_without_a_tick_are_not_slow_frames() {
    let npcs = start(&[("people", 4), ("frames", 2)]);
    for _ in 0..900 {
        let n = next_frame(2.0 * FRAME, 2);
        npcs.tick(n, 2.0 * FRAME, true); // 30 fps, with a tick every other frame, as just after loading
    }
    assert_eq!(sent(SET_PED_DENSITY), Some(1.5));
}

#[test]
fn the_streets_follow_the_clock_to_the_minute() {
    let npcs = start(&[("people", 2)]); // the game's own
    for (hour, minute, want) in [(12, 0, None), (6, 30, Some(1.125)), (3, 59, Some(0.5)), (4, 30, Some(0.625))] {
        answer(GET_CLOCK_HOURS, NOBODY, hour);
        answer(GET_CLOCK_MINUTES, NOBODY, minute);
        run(&npcs, 0.6);
        assert_eq!(sent(SET_PED_DENSITY), want, "{hour}:{minute}");
    }
    set("clock", 0);
    run(&npcs, 0.6);
    assert_eq!(sent(SET_PED_DENSITY), None, "half past four, with the setting off");
}

#[test]
fn the_number_of_people_takes_few_steps_and_does_not_sway() {
    // for each new number the title draws the size of every group on the street again
    let npcs = start(&[("people", 4)]);
    let mut numbers = Vec::new();
    for minute in 0..150 {
        answer(GET_CLOCK_HOURS, NOBODY, 15 + minute / 60);
        answer(GET_CLOCK_MINUTES, NOBODY, minute % 60);
        run(&npcs, 1.0);
        numbers.push(sent(SET_PED_DENSITY).unwrap());
    }
    numbers.dedup();
    assert_eq!(numbers, [1.5, 1.625, 1.75, 1.875], "from three in the afternoon into the rush hour");
    set("people", 2);
    set("clock", 0);
    run(&npcs, 1.0);
    forget();
    for i in 0..200u16 {
        answer(GET_RAIN_LEVEL, NOBODY, (0.31 + 0.01 * f32::from(i % 5)).to_bits().into()); // about the middle between two steps
        run(&npcs, 0.5);
    }
    let mut numbers = all_sent(SET_PED_DENSITY);
    numbers.dedup();
    assert!(numbers.len() <= 2, "rain that comes and goes a little: {numbers:?}");
}

#[test]
fn a_cutscene_on_a_slow_computer_does_not_bring_the_extra_back() {
    let npcs = start(&[("people", 5), ("frames", 2)]);
    for (scene, seconds) in [(0, 60.0), (1, 120.0), (0, 1.0)] {
        answer(IS_CUTSCENE_PLAYING, NOBODY, scene);
        run_at(&npcs, seconds, 0.05); // 20 fps all along
    }
    assert_eq!(sent(SET_PED_DENSITY), None);
}

#[test]
fn rain_and_a_wanted_level_empty_the_streets() {
    let npcs = start(&[("people", 2), ("traffic", 2)]);
    let streets = || [SET_PED_DENSITY, SET_RANDOM_VEHICLE_DENSITY].map(|h| (sent(h).unwrap_or(1.0) * 100.0).round());
    for (what, hash, who, value, want) in [("a downpour", GET_RAIN_LEVEL, NOBODY, ONE, [38.0, 85.0]), ("five stars", GET_PLAYER_WANTED_LEVEL, ME, 5, [25.0, 60.0])] {
        answer(hash, who, value);
        run(&npcs, 1.0);
        assert_eq!(streets(), want, "{what}");
        answer(hash, who, 0);
        run(&npcs, 1.0);
        assert_eq!(streets(), [100.0, 100.0], "after {what}");
    }
    answer(GET_RAIN_LEVEL, NOBODY, ONE);
    answer(GET_PLAYER_WANTED_LEVEL, ME, 5);
    for (rain, heat, want) in [(1, 0, [38.0, 85.0]), (0, 1, [25.0, 60.0]), (0, 0, [100.0, 100.0])] {
        set("rain", rain);
        set("heat", heat);
        run(&npcs, 1.0);
        assert_eq!(streets(), want, "a downpour and five stars, with rain {rain} and heat {heat}");
    }
}

#[test]
fn a_wanted_face_draws_eyes_also_where_the_streets_stay_full() {
    let looks = |heat: u32, stars: u64| {
        let npcs = start(&[("notice", 1), ("heat", heat)]);
        answer(GET_PLAYER_WANTED_LEVEL, ME, stars);
        (0..30).for_each(|i| person([0x200 + i, 0xB], [1.0, 1.5, 0.0]));
        run(&npcs, 20.0);
        street(|s| s.looks.len())
    };
    assert!(looks(0, 5) > 2 * looks(0, 0), "{} with five stars, {} with none", looks(0, 5), looks(0, 0));
    assert_eq!(looks(0, 5), looks(1, 5));
}

#[test]
fn more_traffic_than_the_games_own_needs_a_higher_cap_which_is_put_back() {
    let npcs = start(&[("traffic", 3), ("parked", 2)]);
    run(&npcs, 5.0);
    assert_eq!([SET_RANDOM_VEHICLE_DENSITY, SET_PARKED_VEHICLE_DENSITY].map(sent), [Some(1.25), None], "the parked ones stay the game's own");
    assert_eq!(caps(), [1.25; 2], "without it the title cuts the traffic to 1.0");
    for off in [("on", 0), ("traffic", 2), ("traffic", 1)] {
        let npcs = start(&[("traffic", 5)]);
        run(&npcs, 5.0);
        assert_eq!(caps(), [2.0; 2]);
        set(off.0, off.1);
        run(&npcs, 5.0);
        assert_eq!(caps(), [1.0; 2], "{off:?}");
        forget();
        run(&npcs, 5.0);
        assert!(all_sent(SET_VEHICLE_DENSITY_CAP).is_empty(), "and then left alone");
    }
}

#[test]
fn parked_vehicles_stand_where_they_are_whatever_the_hour_and_the_weather() {
    let npcs = start(&[("parked", 4), ("traffic", 2)]);
    answer(GET_CLOCK_HOURS, NOBODY, 3);
    answer(GET_RAIN_LEVEL, NOBODY, ONE);
    run(&npcs, 5.0);
    assert_eq!((sent(SET_PARKED_VEHICLE_DENSITY), caps()), (Some(1.5), [1.5; 2]));
}

#[test]
fn a_script_that_wants_another_number_of_people_gets_it() {
    for (level, usual, asks) in [
        (4, 1.5, [(0.0, 0.0), (0.5, 0.5), (0.8, 0.8), (3.0, 3.0)]), // the number asked for, and what comes of it
        (5, 2.0, [(0.0, 0.0), (0.5, 0.5), (0.8, 0.8), (2.0, 2.0)]),
        (0, 0.5, [(0.0, 0.0), (0.6, 0.3), (0.8, 0.4), (3.0, 3.0)]), // whoever chose fewer has fewer still
    ] {
        let npcs = start(&[("people", level)]);
        for (asked, people) in asks {
            for (asked, people) in [(None, usual), (Some(asked), people)] {
                street(|s| s.asked = asked);
                for _ in 0..30 {
                    run(&npcs, FRAME);
                    assert_eq!(street(|s| s.people_now), people, "level {level}, and a script wants {asked:?}");
                }
            }
        }
    }
}

#[test]
fn a_limit_a_script_has_set_for_vehicles_stands_until_it_is_lifted() {
    for (what, before) in [("before the mod's first look", 0.0), ("later on", 5.0)] {
        for limit in [[0.2, 0.2], [0.0, 0.0], [0.2, 1.25], [1.25, 0.0]] {
            let npcs = start(&[("traffic", 3)]);
            run(&npcs, before);
            // only the parked or only the moving ones: the other limit is still as it was
            let limit = limit.map(|v| if v == 1.25 { caps()[0] } else { v });
            street(|s| s.caps = limit);
            forget();
            run(&npcs, 30.0);
            assert_eq!(caps(), limit, "{what}");
            street(|s| s.caps = [1.0; 2]);
            run(&npcs, 1.0);
            assert_eq!(caps(), [1.25; 2], "{what}: once it is lifted");
        }
    }
}

#[test]
fn a_title_that_does_not_start_afresh_each_frame_does_not_fill_up_or_empty() {
    for (level, people) in [(5, 2.0), (0, 0.5)] {
        let npcs = start(&[("people", level)]);
        street(|s| s.people_now = 1.0);
        for _ in 0..300 {
            let n = street(|s| { s.clock += FRAME; s.frame += 1; s.frame }); // what was sent in the frame before still stands
            npcs.tick(n, FRAME, true);
            assert_eq!(street(|s| s.people_now), people);
        }
    }
}

#[test]
fn in_another_build_of_the_title_nothing_is_read_from_the_places_known_in_this_one() {
    let npcs = start_on(BUILD + 1, &[("people", 4), ("traffic", 4)]);
    for _ in 0..60 {
        street(|s| (s.asked, s.caps) = (Some(0.3), [0.3; 2])); // whatever it is that lies there
        run(&npcs, FRAME);
        assert_eq!(sent(SET_PED_DENSITY), Some(1.5));
    }
    run(&npcs, 1.0);
    assert_eq!(caps(), [1.5; 2]);
    set("on", 0);
    run(&npcs, 1.0);
    assert_eq!(caps(), [1.0; 2]);
}

#[test]
fn the_log_has_a_line_after_a_minute_and_then_every_ten() {
    let npcs = start(&EVERYTHING);
    crowd();
    let lines = || street(|s| s.log.iter().skip(1).cloned().collect::<Vec<_>>()); // after the one at the start
    run(&npcs, 59.0);
    assert_eq!(lines().len(), 0);
    run(&npcs, 1221.0);
    let lines = lines();
    assert_eq!(lines.len(), 3, "{lines:?}");
    assert!(lines[0].starts_with("1 min") && lines[1].starts_with("11 min") && lines[2].starts_with("21 min"), "{lines:?}");
    // the walker, the fighter, the held one and the other lead on foot, and one car
    assert!(lines[2].contains("on average 4.0 people on foot nearby (at most 4), 3.0 of them of the street, 1.0 vehicles and 1.0 people who fight you"), "{}", lines[2]);
    let glances = orders(WALKER).len();
    assert!(lines[2].contains(&format!("{glances} glances, {glances} seen under way")), "{}", lines[2]);
    assert!(lines[2].contains("1 gave up at gunpoint, 1 with their hands seen up"), "{}", lines[2]);
    assert!(lines[2].contains("33 ms a frame, 0.0 % of them without a turn for the mod"), "{}", lines[2]);
}

#[test]
fn the_log_tells_how_many_frames_passed_without_the_mod() {
    let npcs = start(&[]);
    for i in 0..2400 {
        let frames = 1 + u32::from(i % 4 == 0); // one in five is missed
        let n = next_frame(f64::from(frames) * FRAME, frames);
        npcs.tick(n, f64::from(frames) * FRAME, true);
    }
    street(|s| assert!(s.log[1].contains("33 ms a frame, 20.0 % of them without a turn for the mod"), "{:?}", s.log));
}

#[test]
fn the_log_does_not_count_a_loading_screen_as_missed_frames_and_tells_how_often_a_script_wants_fewer_people() {
    let npcs = start(&[("people", 4)]);
    street(|s| s.asked = Some(0.5));
    run(&npcs, 30.0);
    next_frame(20.0, 600); // the title draws on, but no script runs
    street(|s| s.asked = None);
    run(&npcs, 31.0);
    street(|s| assert!(s.log[1].contains(" 0.0 % of them without a turn") && s.log[1].ends_with("by the game itself 50 % of the time"), "{:?}", s.log));
}

#[test]
fn only_whoever_drives_gets_a_character_and_never_the_players_own_driver() {
    let npcs = start(&[("temper", 3)]);
    let (passenger, cabbie, cab) = ([0x56, 0xB], [0x57, 0xB], [0x91, 0xC]);
    for who in [DRIVER, passenger, cabbie] {
        person(who, [3.0, 4.0, 0.0]);
    }
    street(|s| s.cars = vec![(CAR, vec![DRIVER, passenger]), (cab, vec![cabbie, ME])]);
    run(&npcs, 60.0);
    assert_eq!(done_to(DRIVER), [SET_DRIVER_ABILITY, SET_DRIVER_AGGRESSIVENESS], "once, though the list of people leaves them out");
    assert!(done_to(passenger).is_empty() && done_to(cabbie).is_empty());
    // another choice in the menu counts at once, also for those already on the road
    set("temper", 1);
    forget();
    run(&npcs, 1.0);
    let calm = orders(DRIVER);
    assert!(calm.len() == 2 && f32::from_bits(calm[1].cells[2] as u32) <= 0.31, "{calm:x?}");
}

#[test]
fn a_driver_in_a_fight_keeps_the_games_own_manners() {
    let npcs = start(&[("temper", 1), ("aim", 0)]);
    person(DRIVER, [3.0, 4.0, 0.0]);
    street(|s| s.cars = vec![(CAR, vec![DRIVER])]);
    for (hash, what) in [(IS_PED_IN_COMBAT, "someone after the player"), (IS_PED_A_COP, "police, before any chase")] {
        street(|s| s.answers.retain(|a, _| a.1 != DRIVER));
        answer(hash, DRIVER, 1);
        run(&npcs, 30.0);
        assert!(done_to(DRIVER).is_empty(), "{what}");
    }
}

#[test]
fn a_driver_is_the_same_person_whatever_comes_in_between() {
    let npcs = start(&[("temper", 2)]);
    person(DRIVER, [3.0, 4.0, 0.0]);
    street(|s| s.cars = vec![(CAR, vec![DRIVER])]);
    let character = || orders(DRIVER).iter().rev().take(2).map(|c| c.cells[2]).collect::<Vec<_>>();
    run(&npcs, 1.0);
    let first = character();
    assert_eq!(first.len(), 2);
    for (scene, on, temper) in [(1, 1, 2), (0, 0, 2), (0, 1, 3), (0, 1, 2)] {
        // a cutscene, the mod turned off, another choice, or nothing but time
        for (scene, on, temper) in [(scene, on, temper), (0, 1, 2)] {
            answer(IS_CUTSCENE_PLAYING, NOBODY, scene);
            set("on", on);
            set("temper", temper);
            run(&npcs, 301.0);
        }
        assert_eq!(character(), first, "after scene {scene}, on {on}, temper {temper}");
    }
}

#[test]
fn whoever_shoots_from_a_car_is_a_fighter_too_and_so_are_the_others_in_it() {
    let (gunner, hostage, villain) = ([0x56, 0xB], [0x57, 0xB], [0x58, 0xB]);
    let (hits, rate) = logic::AIMS[3];
    let accurate = [SET_TEMPORARY_ACCURACY, SET_TEMPORARY_SHOOT_RATE];
    for (aim, gun, shot, orders) in [(3, 1, (hits, rate, 1.0), &accurate[..]), (0, 0, (1.0, 100, 0.5), &[SET_DAMAGE_TO_PLAYER])] {
        let npcs = start(&[("aim", aim), ("gun", gun), ("notice", 0), ("temper", 0)]);
        for who in [DRIVER, gunner, hostage, villain] {
            person(who, [3.0, 4.0, 0.0]);
        }
        street(|s| s.cars = vec![(CAR, vec![DRIVER, hostage, villain, hostage, hostage, hostage, hostage, gunner])]);
        run(&npcs, 5.0);
        assert!(done_to(DRIVER).is_empty());
        for who in [DRIVER, gunner, villain] {
            attacks(who, 4);
        }
        answer(GET_ENTITY_POPULATION_TYPE, villain, 7);
        run(&npcs, 5.0);
        for who in [DRIVER, gunner] {
            assert_eq!(shoots(who), shot, "aim {aim}, shots {gun}");
            assert!(done_to(who).iter().all(|h| orders.contains(h)), "what is the game's own is left alone: {:x?}", done_to(who));
        }
        assert!(done_to(hostage).is_empty());
        assert!(done_to(villain).is_empty(), "a story's own shoots as the story wants");
    }
}

#[test]
fn whoever_gives_up_keeps_the_hands_up_until_the_gun_leaves_them() {
    let npcs = start(&[("yield", 2), ("notice", 2)]);
    person(HELD, [2.0, 3.0, 0.0]);
    aim_at(HELD);
    run(&npcs, 0.1);
    let first: Vec<(u64, Vec<u64>)> = orders(HELD).into_iter().map(|c| (c.hash, c.cells[2..].to_vec())).collect();
    let task = vec![10_000, ME[0], ME[1], 0xFFFF_FFFF, 0];
    assert_eq!(first, [(SET_BLOCKING_OF_EVENTS, vec![1]), (SET_PED_KEEP_TASK, vec![1]), (TASK_HANDS_UP, task)], "at once");
    for second in 0..60 {
        run(&npcs, 1.0);
        assert!(street(|s| s.hands[&HELD] > s.clock) && blocked() == [HELD], "their hands are down after {second} s");
    }
    assert!(done_to(HELD)[3..].iter().all(|h| *h == UPDATE_HANDS_UP_DURATION), "no second task, no glance: {:x?}", orders(HELD));
    // a slip of the aim changes nothing
    aim_at(NOBODY);
    run(&npcs, 1.0);
    aim_at(HELD);
    run(&npcs, 1.0);
    assert_eq!(blocked(), [HELD]);
    aim_at(NOBODY);
    forget();
    let lowered = street(|s| s.clock);
    run(&npcs, 10.0);
    let end = orders(HELD);
    assert_eq!(done_to(HELD)[..3], LET_GO, "free to react first, then off");
    assert!(end[0].cells[2] == 0 && end[1].cells[2] == 0 && end[2].cells[2..4] == ME);
    assert!((1.0..2.5).contains(&(end[2].at - lowered)), "{} s", end[2].at - lowered);
    assert!(blocked().is_empty() && street(|s| s.hands.is_empty()));
}

#[test]
fn not_everyone_gives_up_and_nobody_is_asked_twice_in_a_row() {
    let npcs = start(&[("yield", 1), ("notice", 0)]);
    let mut gave_up = 0;
    for i in 0..200 {
        let who = [0x300 + i, 0xB];
        street(|s| s.people = vec![(who, [2.0, 3.0, 0.0])]);
        aim_at(who);
        run(&npcs, 2.0);
        aim_at(NOBODY);
        run(&npcs, 2.0);
        aim_at(who);
        run(&npcs, 1.0); // four seconds later: no second draw
        let hands = done_to(who).iter().filter(|h| **h == TASK_HANDS_UP).count();
        assert!(hands <= 1);
        gave_up += hands;
    }
    assert!((60..=100).contains(&gave_up), "four in ten: {gave_up} of 200");
    aim_at(NOBODY);
    run(&npcs, 5.0);
    assert!(blocked().is_empty());
}

#[test]
fn a_controllers_lock_on_counts_as_aim_and_bare_hands_do_not() {
    let npcs = start(&[("yield", 2), ("notice", 0)]);
    person(HELD, [2.0, 3.0, 0.0]);
    street(|s| s.locked = HELD);
    for hand in [0, 1] {
        answer(IS_PED_ARMED, ME, hand);
        run(&npcs, 5.0);
        assert!(orders(HELD).is_empty(), "no gun in the hand");
    }
    answer(IS_PED_ARMED, ME, 4);
    run(&npcs, 1.0);
    assert!(done_to(HELD).contains(&TASK_HANDS_UP));
}

#[test]
fn some_do_not_give_up_whatever_the_setting() {
    for (what, hash, value) in [
        ("police", IS_PED_A_COP, 1), ("with a gun", IS_PED_ARMED, 4), ("with a knife", IS_PED_ARMED, 1), ("in a fight", IS_PED_IN_COMBAT, 1), ("in a vehicle", IS_PED_IN_ANY_VEHICLE, 1),
        ("shot down", GET_ENTITY_HEALTH, 8), ("falling", IS_PED_RAGDOLL, 1), ("giving up the game's own way", GET_SCRIPT_TASK_STATUS, 1),
    ] {
        let npcs = start(&[("yield", 2), ("notice", 0)]);
        person(HELD, [2.0, 3.0, 0.0]);
        aim_at(HELD);
        answer(hash, HELD, value);
        run(&npcs, 30.0);
        assert!(orders(HELD).is_empty(), "{what}: {:x?}", orders(HELD));
        forget();
        run(&npcs, 1.0);
        assert!(about(HELD).len() <= 60, "{what}: {} questions in a second", about(HELD).len());
    }
}

#[test]
fn someone_the_game_itself_has_react_to_nothing_stays_that_way() {
    let npcs = start(&[("yield", 2), ("notice", 0)]);
    person(HELD, [2.0, 3.0, 0.0]);
    street(|s| s.blocked.push(HELD));
    aim_at(HELD);
    run(&npcs, 30.0);
    aim_at(NOBODY);
    run(&npcs, 5.0);
    assert!(orders(HELD).is_empty() && blocked() == [HELD], "{:x?}", orders(HELD));
}

#[test]
fn someone_too_far_away_does_not_know_that_they_are_aimed_at() {
    let npcs = start(&[("yield", 2), ("notice", 0)]);
    person(HELD, [20.0, 25.0, 0.0]);
    aim_at(HELD);
    run(&npcs, 30.0);
    assert!(orders(HELD).is_empty());
    street(|s| s.people[0].1 = [5.0, 5.0, 0.0]);
    run(&npcs, 1.0);
    assert!(done_to(HELD).contains(&TASK_HANDS_UP), "but does as soon as the player comes closer");
}

#[test]
fn whoever_is_held_is_let_go_whatever_happens() {
    let happenings: [(&str, fn(), usize); 5] = [
        ("the mod is turned off", || set("on", 0), 3),
        ("the setting is turned off", || set("yield", 0), 3),
        ("a cutscene starts, which has its own ideas of who runs", || answer(IS_CUTSCENE_PLAYING, NOBODY, 1), 2),
        ("they are hurt", || answer(GET_ENTITY_HEALTH, HELD, 150), 3),
        ("the player puts the gun away", || answer(IS_PED_ARMED, ME, 0), 3),
    ];
    for (what, happens, orders) in happenings {
        let npcs = held();
        happens();
        run(&npcs, 3.0);
        assert_eq!(done_to(HELD), LET_GO[..orders], "{what}");
        assert!(blocked().is_empty(), "{what}");
    }
}

#[test]
fn whoever_was_let_go_is_not_asked_again_at_once() {
    let endings: [(&str, fn()); 4] = [
        ("they are hurt", || answer(GET_ENTITY_HEALTH, HELD, 150)),
        ("their hands come down", || street(|s| s.hands.clear())),
        ("the game has them react again, and their hands come down", || street(|s| (s.hands, s.blocked) = Default::default())),
        ("the gun leaves them for a moment", || aim_at(NOBODY)),
    ];
    for (what, ends) in endings {
        let npcs = held();
        run(&npcs, 20.0); // longer than the rest from one draw to the next
        forget();
        ends();
        run(&npcs, 3.5);
        aim_at(HELD);
        run(&npcs, 15.0);
        assert!(blocked().is_empty() && !done_to(HELD).contains(&TASK_HANDS_UP), "{what}: {:x?}", done_to(HELD));
        run(&npcs, 200.0);
        assert!(done_to(HELD).contains(&TASK_HANDS_UP), "{what}: but may be some time later");
    }
}

#[test]
fn someone_shot_down_with_their_hands_up_is_let_go_but_not_told_to_run() {
    let npcs = held();
    answer(GET_ENTITY_HEALTH, HELD, 8);
    run(&npcs, 5.0);
    assert_eq!(done_to(HELD), LET_GO[..2]);
}

#[test]
fn hands_that_come_down_are_not_ordered_up_again_while_it_is_sorted_out() {
    let npcs = held();
    run(&npcs, 14.0); // long enough for the next draw
    street(|s| { s.hands.clear(); s.busy.push(HELD) });
    forget();
    run(&npcs, 2.5);
    assert!(orders(HELD).is_empty(), "{:x?}", orders(HELD));
}

#[test]
fn hands_that_someone_else_ordered_up_are_left_to_them() {
    let npcs = start(&[("yield", 2), ("notice", 0)]);
    person(HELD, [2.0, 3.0, 0.0]);
    street(|s| s.hands.insert(HELD, f64::MAX));
    aim_at(HELD);
    run(&npcs, 30.0);
    aim_at(NOBODY);
    run(&npcs, 5.0);
    assert!(orders(HELD).is_empty(), "{:x?}", orders(HELD));
}

/// The mod with someone who has had their hands up for eight seconds.
fn held() -> Npcs {
    let npcs = start(&[("yield", 2), ("notice", 0)]);
    person(HELD, [2.0, 3.0, 0.0]);
    aim_at(HELD);
    run(&npcs, 8.0);
    assert_eq!(blocked(), [HELD]);
    forget();
    npcs
}

#[test]
fn a_story_that_takes_over_someone_who_is_held_is_not_disturbed() {
    let npcs = held();
    answer(GET_ENTITY_POPULATION_TYPE, HELD, 7);
    run(&npcs, 30.0);
    assert!(orders(HELD).is_empty(), "{:x?}", orders(HELD));
}

#[test]
fn someone_whose_hands_never_go_up_is_free_again_and_not_chased_away() {
    let npcs = start(&[("yield", 2), ("notice", 0)]);
    street(|s| s.busy.push(HELD));
    person(HELD, [2.0, 3.0, 0.0]);
    aim_at(HELD);
    run(&npcs, 4.0);
    assert_eq!(done_to(HELD)[3..], LET_GO[..2]);
    assert!(blocked().is_empty());
}

#[test]
fn a_fault_ends_what_is_done_to_people_but_lets_the_held_go() {
    let npcs = held();
    street(|s| s.faults = 1);
    run(&npcs, 60.0);
    assert_eq!(done_to(HELD), LET_GO[..2]);
    assert!(blocked().is_empty());
    assert_eq!(sent(SET_PED_DENSITY), Some(1.5), "the streets go on");
}

#[test]
fn whoever_fights_shoots_as_chosen_all_the_time_and_as_before_afterwards() {
    let npcs = start(&[("aim", 3), ("gun", 2), ("notice", 0)]);
    person(FIGHTER, [3.0, 4.0, 0.0]);
    person(WALKER, [3.0, 4.0, 0.0]);
    attacks(FIGHTER, 4);
    answer(IS_PED_A_COP, FIGHTER, 1); // whose aim the title itself sets anew twice a second
    answer(GET_DAMAGE_TO_PLAYER, FIGHTER, 0.5f32.to_bits().into());
    run(&npcs, 1.0);
    let (hits, rate) = logic::AIMS[3];
    for _ in 0..60 {
        for _ in 0..10 {
            run(&npcs, 0.1);
            assert_eq!(shoots(FIGHTER), (hits, rate, 0.75), "half as much again as their own, and not more each time");
        }
    }
    assert_eq!(done_to(FIGHTER).iter().filter(|h| **h == SET_DAMAGE_TO_PLAYER).count(), 1);
    assert!(orders(WALKER).is_empty(), "nobody else");
    // one setting at a time
    set("gun", 1);
    run(&npcs, 2.0);
    assert_eq!(shoots(FIGHTER), (hits, rate, 0.5));
    set("aim", 0);
    forget();
    run(&npcs, 2.0);
    assert_eq!(shoots(FIGHTER), (1.0, 100, 0.5));
    assert!(orders(FIGHTER).is_empty(), "the rest wears off by itself");
}

#[test]
fn the_setting_for_shots_counts_for_shots_only() {
    for (gun, hurts) in [(0, 0.5), (1, 1.0), (2, 1.5), (3, 2.0)] {
        for (what, hand, hurts) in [("bare hands", 0, 1.0), ("a knife", 1, 1.0), ("a gun", 4, hurts)] {
            let npcs = start(&[("gun", gun), ("notice", 0)]);
            person(FIGHTER, [3.0, 4.0, 0.0]);
            attacks(FIGHTER, hand);
            run(&npcs, 5.0);
            assert_eq!(shoots(FIGHTER), (1.0, 100, hurts), "{what}, setting {gun}");
        }
    }
}

#[test]
fn whoever_outlives_hundreds_of_others_hurts_no_more_for_it() {
    let npcs = start(&[("gun", 3), ("aim", 3), ("notice", 0)]);
    let others: Vec<Pair> = (0..900).map(|i| [0x1000 + i, 0xB]).collect();
    attacks(FIGHTER, 4);
    others.iter().for_each(|who| attacks(*who, 4));
    for wave in others.chunks(20) {
        street(|s| s.people = wave.iter().chain([&FIGHTER]).map(|who| (*who, [3.0, 4.0, 0.0])).collect());
        run(&npcs, 1.0);
        assert!(shoots(FIGHTER).2 <= 2.0, "{:?}", shoots(FIGHTER));
    }
    assert_eq!(shoots(FIGHTER).2, 2.0);
    set("on", 0);
    run(&npcs, 1.0);
    for who in others.iter().chain([&FIGHTER]) {
        assert_eq!(shoots(*who).2, 1.0, "{who:x?} has their own back");
    }
}

#[test]
fn what_the_game_keeps_is_repeated_while_changed_and_put_back_when_off() {
    let npcs = start(&[("melee", 3), ("cops", 0)]);
    run(&npcs, 10.0);
    let blows = || all_sent(SET_MELEE_DAMAGE);
    assert!((10..=22).contains(&blows().len()) && blows().iter().all(|v| *v == 2.0), "{:?}", blows());
    let cops = || street(|s| s.calls.iter().filter(|c| c.hash == SET_CREATE_RANDOM_COPS).map(|c| c.cells[0]).collect::<Vec<_>>());
    assert!(cops().len() >= 10 && cops().iter().all(|on| *on == 0));
    set("on", 0);
    forget();
    run(&npcs, 10.0);
    assert_eq!((blows(), cops()), (vec![1.0], vec![1]), "once");
    let npcs = start(&[]);
    run(&npcs, 10.0);
    assert!(blows().is_empty() && cops().is_empty(), "never touched while the game's own");
}

#[test]
fn an_answer_that_does_not_come_is_never_taken_for_a_go_ahead() {
    for hash in [GET_ENTITY_POPULATION_TYPE, IS_ENTITY_A_PED, IS_PED_A_PLAYER, IS_ENTITY_DEAD, IS_PED_HUMAN] {
        let npcs = start(&EVERYTHING);
        crowd();
        street(|s| s.lacks = Some(hash));
        run(&npcs, 60.0);
        for who in EVERYONE {
            assert!(orders(who).is_empty(), "{hash:x}: {:x?}", orders(who));
        }
    }
    for hash in [IS_PED_A_COP, IS_PED_IN_COMBAT, IS_PED_IN_ANY_VEHICLE, IS_PED_RAGDOLL, GET_BLOCKING_OF_EVENTS, GET_ENTITY_HEALTH, GET_ENTITY_COORDS, GET_SCRIPT_TASK_STATUS, IS_PED_ARMED] {
        let npcs = start(&EVERYTHING);
        crowd();
        street(|s| s.lacks = Some(hash));
        run(&npcs, 60.0);
        assert!(!done_to(HELD).contains(&TASK_HANDS_UP), "{hash:x}");
    }
}

#[test]
fn whatever_the_title_lacks_nobody_is_left_behind_changed() {
    for hash in ALL {
        let npcs = start(&EVERYTHING);
        crowd();
        run(&npcs, 5.0); // as when a native starts to fault in the middle of a game
        street(|s| s.lacks = Some(*hash));
        run(&npcs, 20.0);
        aim_at(NOBODY);
        set("on", 0);
        run(&npcs, 5.0);
        if *hash != SET_BLOCKING_OF_EVENTS {
            assert!(blocked().is_empty(), "{hash:x}");
        }
        forget();
        run(&npcs, 5.0);
        street(|s| assert!(!s.calls.iter().any(|c| c.order), "{hash:x}: {:x?}", s.calls.iter().find(|c| c.order)));
    }
}

#[test]
fn turned_off_the_mod_gives_back_all_it_changed() {
    let npcs = start(&[("aim", 3), ("gun", 3), ("traffic", 5), ("yield", 2)]);
    crowd();
    run(&npcs, 5.0);
    assert!(shoots(FIGHTER) != (1.0, 100, 1.0) && caps() == [2.0; 2] && blocked() == [HELD]);
    set("on", 0);
    run(&npcs, 5.0);
    assert_eq!((shoots(FIGHTER), caps(), blocked()), ((1.0, 100, 1.0), [1.0; 2], vec![]));
}

#[test]
fn turned_off_the_mod_does_nothing_at_all() {
    let npcs = start(&EVERYTHING);
    crowd();
    set("on", 0);
    run(&npcs, 60.0);
    street(|s| assert!(!s.calls.iter().any(|c| c.order), "{:x?}", s.calls.iter().find(|c| c.order)));
    for who in EVERYONE {
        assert_eq!(about(who).len(), 0);
    }
}

#[test]
fn a_frame_between_two_looks_around_costs_a_handful_of_calls() {
    let npcs = start(&EVERYTHING);
    crowd();
    aim_at(NOBODY);
    run(&npcs, 65.0);
    forget();
    run(&npcs, 10.0);
    let mut per_frame: HashMap<u64, usize> = HashMap::new();
    street(|s| s.calls.iter().for_each(|c| *per_frame.entry(c.at.to_bits()).or_default() += 1));
    let mut counts: Vec<usize> = per_frame.into_values().collect();
    counts.sort();
    assert!(counts.len() == 300 && counts[250] <= 8, "{counts:?}");
}
