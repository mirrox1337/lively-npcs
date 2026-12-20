//! Lively NPCs for PengVIn: more (or fewer) people and traffic, thinned at night and thickened at rush hour, and how
//! hard NPCs hit. Only natives that take one number or one switch are used.
//! Twice a second the people near the player are gone through (`GET_PED_NEARBY_PEDS`, read the way Villain Wear's
//! menu calm reads it): drivers get a character of their own, and people on foot close by may glance at the player.
//! Only ambient people: never the player, the other lead, story or mission characters, the dead, or animals.

pub mod logic;

use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

use logic::{AIM_NAMES, HIT_NAMES, HITS, LEVEL_NAMES, NOTICE_NAMES, TEMPER_NAMES, YIELD_NAMES};
use pengvin_mod::{Host, LogLevel, NativeMod, declare_mod};

// Native hashes for title 1.0.2.1, from PengVIn's native catalogue; each takes one float (or one bool).
const GET_CLOCK_HOURS: u64 = 0x3D4E_6E66_37D3_0DF7;
const GET_PLAYER_WANTED_LEVEL: u64 = 0xF674_0262_543A_CD06; // (player ped) -> stars, as ViceHook's menu calls it
const GET_RAIN_LEVEL: u64 = 0x3ECF_DDB4_6CE4_A0B3; // () -> float, 0 to 1; "corroborated" in ViceHook's table
const PEOPLE: [u64; 3] = [
    0x20E1_0293_D13A_DD21, // SET_PED_DENSITY_MULTIPLIER_THIS_FRAME
    0x5E3F_C767_85AA_9EBC, // SET_SCENARIO_PED_DENSITY_MULTIPLIER_THIS_FRAME
    0x1DF5_91DA_54F2_AAC0, // _SET_WANDERING_PED_DENSITY_MULTIPLIER_THIS_FRAME
];
const TRAFFIC: [u64; 2] = [
    0x03D8_4ECC_9F9C_8B14, // SET_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME
    0x6F1E_15F3_E06E_2BBB, // SET_RANDOM_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME
];
const PARKED: [u64; 1] = [0xC729_E2B5_0120_5689]; // SET_PARKED_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME
const SET_GUN_DAMAGE: u64 = 0x78ED_A361_3BAC_C1C1; // _SET_MODIFIER_FOR_AI_WEAPON_DAMAGE
const SET_MELEE_DAMAGE: u64 = 0x22BE_8DAB_99B9_F212; // SET_AI_MELEE_WEAPON_DAMAGE_MODIFIER
const SET_CREATE_RANDOM_COPS: u64 = 0xFDB2_AC92_EFD1_974D;
// For the people nearby. Entities are two cells; the argument cells are as Villain Wear passes them.
const PLAYER_PED_ID: u64 = 0x6471_F11F_F69D_8A77;
const GET_PED_NEARBY_PEDS: u64 = 0x8173_B594_DC07_0A03; // (ped, out, 0xFFFFFFFF): a pointer to a managed array in `out`
const DOES_ENTITY_EXIST: u64 = 0xD1F0_E988_2BD4_2914;
const IS_ENTITY_A_PED: u64 = 0xD225_B15A_307E_896E;
const IS_PED_A_PLAYER: u64 = 0x7393_4974_EDAC_B3CB;
const IS_ENTITY_DEAD: u64 = 0x18AF_B445_82A4_E077;
const IS_PED_HUMAN: u64 = 0x566D_8862_467F_F9E2;
const IS_ENTITY_A_MISSION_ENTITY: u64 = 0xB24B_442E_EC7E_6F09;
const GET_ENTITY_POPULATION_TYPE: u64 = 0x4928_47A4_521D_779D; // 1 to 5: ambient
const IS_PED_IN_ANY_VEHICLE: u64 = 0xE2DA_35F4_6685_4298;
const GET_ENTITY_COORDS: u64 = 0x6C66_0BB2_5792_A0F9;
const SET_DRIVER_ABILITY: u64 = 0xFBD0_3A3C_4E6A_0057; // (ped, float)
const SET_DRIVER_AGGRESSIVENESS: u64 = 0x35EF_B1C3_58CE_09F7; // (ped, float)
// (ped, entity, milliseconds, flags, priority, 0): the layout is inferred from ViceHook's table, where it is unnamed
const TASK_LOOK_AT_ENTITY: u64 = 0x794E_332B_FAC1_C285;
// All "corroborated" in ViceHook's table for this title.
// The pair ViceHook's menu uses in this title to find who the player aims at: (player index, out entity) -> bool.
const GET_PLAYER_INDEX: u64 = 0x26A8_372B_B81C_7A4F;
const GET_ENTITY_PLAYER_IS_FREE_AIMING_AT: u64 = 0xF47C_F152_597E_83EE;
const IS_PED_ARMED: u64 = 0xF5C1_568E_3496_F097; // (ped, kinds of weapon: 7 for any)
const IS_CUTSCENE_PLAYING: u64 = 0x5729_0336_25ED_A6F2; // () -> bool
const GET_SECONDARY_PLAYER_PED: u64 = 0xDA47_D31E_9BE2_9968; // () -> the other lead, as Villain Wear names it
/// Every native the scan of people uses, for the note at the start.
const SCAN: [u64; 21] = [
    PLAYER_PED_ID, GET_PED_NEARBY_PEDS, DOES_ENTITY_EXIST, IS_ENTITY_A_PED, IS_PED_A_PLAYER, IS_ENTITY_DEAD, IS_PED_HUMAN,
    IS_ENTITY_A_MISSION_ENTITY, GET_ENTITY_POPULATION_TYPE, IS_PED_IN_ANY_VEHICLE, GET_ENTITY_COORDS, SET_DRIVER_ABILITY,
    SET_DRIVER_AGGRESSIVENESS, TASK_LOOK_AT_ENTITY, GET_PLAYER_INDEX, GET_ENTITY_PLAYER_IS_FREE_AIMING_AT, IS_PED_ARMED,
    TASK_HANDS_UP, IS_PED_IN_COMBAT, SET_PED_ACCURACY, SET_PED_SHOOT_RATE,
];
/// The title writes through out pointers with aligned stores (ViceHook's menu notes the same), so out cells are 16-aligned.
#[repr(align(16))]
#[derive(Default)]
struct Out([u64; 8]);
const TASK_HANDS_UP: u64 = 0x8658_06EF_0D15_4CE6; // (ped, milliseconds, facing entity, int, int)
const IS_PED_IN_COMBAT: u64 = 0x9959_D871_B7A6_0E03; // (ped, target)
const SET_PED_ACCURACY: u64 = 0xE2B6_2149_8510_47A3; // (ped, 0 to 100)
const SET_PED_SHOOT_RATE: u64 = 0x66F8_AD23_9EB2_5FDD; // (ped, 0 to 100)
const SCAN_EVERY: f64 = 0.5;
const MOST: usize = 24; // people looked at per scan

#[derive(Default)]
struct State {
    gun: Option<f32>,
    melee: Option<f32>,
    cops: Option<f32>, // 1.0 on, 0.0 off, as `logic::change` keeps it
    said: bool,
    clock: f64,        // seconds this mod has ticked
    scan_at: f64,
    seed: u64,
    drivers: logic::Seen,
    glanced: logic::Seen,
    fighters: logic::Seen,
    mood: f32,         // for new drivers: see `logic::mood`
    stars: i32,        // the wanted level, when the mod follows it
    said_at: u32,      // the count, in fifties, last logged
    yielded: logic::Seen,
    more: (u32, u32),  // fighters given an aim, people who gave up
    broken: bool,      // a scan faulted: no more scans this run
    counts: (u32, u32), // drivers given a character, glances
}

struct Npcs {
    host: Host,
    state: Mutex<State>,
    ids: [AtomicU32; 14],
}

impl Npcs {
    fn id(&self, i: usize) -> u32 { self.ids[i].load(Ordering::Relaxed) }

    /// Goes through the people near the player once. On the script thread, inside the host's fault guard.
    fn scan(&self, s: &mut State, [temper, notice, aim, give]: [usize; 4]) {
        let (n, mem) = (self.host.natives(), self.host.memory());
        // SAFETY (all calls below): on the title's script thread, with the cells each native takes.
        let call = |hash: u64, args: &[u64]| if n.exists(hash) { unsafe { n.call::<2>(hash, args) } } else { None };
        let yes = |hash: u64, args: &[u64]| call(hash, args).is_some_and(|r| r[0] & 0xFF != 0);
        let at = |h: (u64, u64)| call(GET_ENTITY_COORDS, &[h.0, h.1, 0]).map(|r| [f32::from_bits(r[0] as u32), f32::from_bits((r[0] >> 32) as u32), f32::from_bits(r[1] as u32)]);
        let Some(me) = call(PLAYER_PED_ID, &[]).map(|r| (r[0], r[1])).filter(|h| (h.0 | h.1) != 0) else { return };
        let Some(here) = at(me) else { return };
        // a scene directs its own people
        if yes(IS_CUTSCENE_PLAYING, &[]) {
            return;
        }
        // who the player aims a gun at, if anyone
        let mut aimed = None;
        if give > 0 && let Some(index) = call(GET_PLAYER_INDEX, &[]) {
            let mut t = Out::default();
            if yes(GET_ENTITY_PLAYER_IS_FREE_AIMING_AT, &[index[0] & 0xFFFF_FFFF, t.0.as_mut_ptr() as u64]) {
                // SAFETY: our own buffer; the title wrote an entity (two cells) into it behind the compiler's back.
                let got = unsafe { (std::ptr::read_volatile(t.0.as_ptr()), std::ptr::read_volatile(t.0.as_ptr().add(1))) };
                aimed = ((got.0 | got.1) != 0).then_some(got);
            }
        }
        let partner = call(GET_SECONDARY_PLAYER_PED, &[]).map(|r| (r[0], r[1]));
        let mut out = Out::default();
        if call(GET_PED_NEARBY_PEDS, &[me.0, me.1, out.0.as_mut_ptr() as u64, 0xFFFF_FFFF]).is_none() {
            return;
        }
        // SAFETY: our own buffer; the title wrote its first cell behind the compiler's back.
        let arr = unsafe { std::ptr::read_volatile(out.0.as_ptr()) } as usize;
        let read = |a: usize| { let mut b = [0u8; 8]; mem.read(a, &mut b).then(|| u64::from_le_bytes(b)) };
        for h in logic::handles(read, arr, MOST) {
            let e = [h.0, h.1];
            if h == me || Some(h) == partner || !yes(DOES_ENTITY_EXIST, &e) || !yes(IS_ENTITY_A_PED, &e) || yes(IS_PED_A_PLAYER, &e) || yes(IS_ENTITY_DEAD, &e) || !yes(IS_PED_HUMAN, &e) || yes(IS_ENTITY_A_MISSION_ENTITY, &e) {
                continue;
            }
            if !call(GET_ENTITY_POPULATION_TYPE, &e).is_some_and(|r| (1..=5).contains(&(r[0] as u32))) {
                continue;
            }
            // whoever fights the player, on foot or from a vehicle: an aim once per fighter
            let fights = yes(IS_PED_IN_COMBAT, &[h.0, h.1, me.0, me.1]);
            if fights && aim > 0 && s.fighters.due(h, s.clock, 600.0) && let Some((accuracy, rate)) = logic::aim(aim, logic::next(&mut s.seed)) {
                call(SET_PED_ACCURACY, &[h.0, h.1, accuracy as u64]);
                call(SET_PED_SHOOT_RATE, &[h.0, h.1, rate as u64]);
                s.more.0 += 1;
            }
            if yes(IS_PED_IN_ANY_VEHICLE, &[h.0, h.1, 0, 0, 0]) {
                // a character once per driver (again after ten minutes: the title reuses handles)
                if temper > 0 && s.drivers.due(h, s.clock, 600.0) {
                    let (ability, aggressive) = logic::driver(temper, s.mood, logic::next(&mut s.seed));
                    call(SET_DRIVER_ABILITY, &[h.0, h.1, u64::from(ability.to_bits())]);
                    call(SET_DRIVER_AGGRESSIVENESS, &[h.0, h.1, u64::from(aggressive.to_bits())]);
                    s.counts.0 += 1;
                }
            } else if fights {
                // left to the fight
            } else if aimed == Some(h) {
                // one draw per person and 20 seconds; the armed (police among them) and those who do not give up do as the game has them
                if s.yielded.due(h, s.clock, 20.0) && !yes(IS_PED_ARMED, &[h.0, h.1, 7]) && logic::yields(give, logic::next(&mut s.seed)) {
                    call(TASK_HANDS_UP, &[h.0, h.1, 6000, me.0, me.1, (-1i32) as u32 as u64, 0]);
                    s.more.1 += 1;
                }
            } else if notice > 0 && s.glanced.due(h, s.clock, 25.0) {
                let dist = at(h).map_or(f32::MAX, |p| ((p[0] - here[0]).powi(2) + (p[1] - here[1]).powi(2) + (p[2] - here[2]).powi(2)).sqrt());
                if logic::notices(notice, s.stars, dist, logic::next(&mut s.seed)) {
                    call(TASK_LOOK_AT_ENTITY, &[h.0, h.1, me.0, me.1, logic::glance_ms(dist, logic::next(&mut s.seed)), 0, 2, 0]);
                    s.counts.1 += 1;
                }
            }
        }
        let all = s.counts.0 + s.counts.1 + s.more.0 + s.more.1;
        if all / 50 > s.said_at {
            s.said_at = all / 50;
            self.host.log(LogLevel::Info, &format!("so far: {} drivers given a character, {} glances, {} fighters given an aim, {} gave up at gunpoint", s.counts.0, s.counts.1, s.more.0, s.more.1));
        }
    }
}

impl NativeMod for Npcs {
    fn init(host: Host) -> Result<Self, String> {
        use std::hash::BuildHasher;
        let seed = std::collections::hash_map::RandomState::new().hash_one(0u8) | 1;
        Ok(Self { host, state: Mutex::new(State { seed, mood: 1.0, ..State::default() }), ids: Default::default() })
    }

    fn register(&self, host: Host) -> Result<(), String> {
        let cfg = host.config();
        let ids = [
            cfg.register_bool("on", "Lively NPCs", "Turns everything below on or off.", true, None, 0),
            cfg.register_choice("people", "People on the streets", "How many people walk and stand around.", &LEVEL_NAMES, 4, None, 0),
            cfg.register_choice("traffic", "Traffic", "How many vehicles drive around.", &LEVEL_NAMES, 3, None, 0),
            cfg.register_choice("parked", "Parked vehicles", "How many vehicles stand parked.", &LEVEL_NAMES, 2, None, 0),
            cfg.register_bool("clock", "Follow the time of day", "Half as busy from 01 to 04, thinner late and early, busier at rush hour.", true, None, 0),
            cfg.register_choice("gun", "NPC gun damage", "How much the shots of NPCs hurt.", &HIT_NAMES, 1, None, 0),
            cfg.register_choice("melee", "NPC punches", "How much the punches and blows of NPCs hurt.", &HIT_NAMES, 1, None, 0),
            cfg.register_bool("cops", "Police patrols", "Whether police drive and walk around on their own.", true, None, 0),
            cfg.register_choice("temper", "Drivers", "Each driver near you gets a character of their own: how well and how pushily they drive.", &TEMPER_NAMES, 2, None, 0),
            cfg.register_choice("notice", "People notice you", "People on foot close by may turn their head to you for a moment.", &NOTICE_NAMES, 1, None, 0),
            cfg.register_choice("aim", "People who fight you", "How well police and others who shoot at you aim, and how fast they fire.", &AIM_NAMES, 0, None, 0),
            cfg.register_choice("yield", "At gunpoint", "People on foot you aim a gun at may put their hands up instead of running.", &YIELD_NAMES, 1, None, 0),
            cfg.register_bool("rain", "Follow the weather", "Rain empties the pavements (down to four in ten in a downpour) and thins the traffic a little.", true, None, 0),
            cfg.register_bool("heat", "Follow your wanted level", "People clear the streets as the stars rise: 15 % fewer people and 8 % less traffic with each.", true, None, 0),
        ];
        for (slot, id) in self.ids.iter().zip(ids) {
            slot.store(id.ok_or("a setting could not be registered")?, Ordering::Relaxed);
        }
        Ok(())
    }

    fn tick(&self, _frame: u32, dt: f64, player_ready: bool) {
        let n = self.host.natives();
        if !player_ready || !n.on_script_thread() {
            return;
        }
        let cfg = self.host.config();
        let Ok(mut s) = self.state.lock() else { return };
        let on = cfg.get_bool(self.id(0));
        let float = |hash: u64, v: f32| {
            // SAFETY: on the title's script thread; each of these natives takes one cell and returns nothing.
            if n.exists(hash) { unsafe { n.call_void(hash, &[u64::from(v.to_bits())]) }; }
        };
        // densities hold for one frame only, so they are sent every frame, and nothing needs undoing
        if on {
            // SAFETY: on the script thread; the native takes nothing and returns one cell.
            let hour = cfg.get_bool(self.id(4)).then(|| unsafe { n.call::<1>(GET_CLOCK_HOURS, &[]) }.map_or(12, |r| r[0] as u32));
            // SAFETY: on the script thread; nothing in, one float cell out.
            let rain = if cfg.get_bool(self.id(12)) && n.exists(GET_RAIN_LEVEL) { unsafe { n.call::<1>(GET_RAIN_LEVEL, &[]) }.map_or(0.0, |r| f32::from_bits(r[0] as u32)) } else { 0.0 };
            let mut stars = 0;
            if cfg.get_bool(self.id(13)) && n.exists(GET_PLAYER_WANTED_LEVEL) && n.exists(PLAYER_PED_ID) {
                // SAFETY: on the script thread; nothing in and an entity (two cells) out, then that entity in and one int out.
                let me = unsafe { n.call::<2>(PLAYER_PED_ID, &[]) }.filter(|r| (r[0] | r[1]) != 0);
                stars = me.and_then(|me| unsafe { n.call::<1>(GET_PLAYER_WANTED_LEVEL, &me) }).map_or(0, |r| r[0] as i32);
            }
            (s.mood, s.stars) = (logic::mood(hour, rain), stars);
            // what stays out in a downpour, and what each star takes away: people, traffic, parked
            for (setting, natives, keeps, per_star) in [(1, &PEOPLE[..], 0.4, 0.15), (2, &TRAFFIC[..], 0.85, 0.08), (3, &PARKED[..], 1.0, 0.0)] {
                let share = logic::by_rain(rain, keeps) * logic::by_wanted(stars, per_star);
                if let Some(m) = logic::density(cfg.get_choice(self.id(setting)) as usize, hour, share) {
                    natives.iter().for_each(|h| float(*h, m));
                }
            }
        }
        // these the game keeps: sent when they change, and put back when the mod or the setting is turned off
        let hit = |i: usize| if on { logic::HITS[(cfg.get_choice(self.id(i)) as usize).min(HITS.len() - 1)] } else { 1.0 };
        if let Some(v) = logic::change(&mut s.gun, hit(5)) { float(SET_GUN_DAMAGE, v) }
        if let Some(v) = logic::change(&mut s.melee, hit(6)) { float(SET_MELEE_DAMAGE, v) }
        let cops = if on && !cfg.get_bool(self.id(7)) { 0.0 } else { 1.0 };
        if let Some(v) = logic::change(&mut s.cops, cops) && n.exists(SET_CREATE_RANDOM_COPS) {
            // SAFETY: on the script thread; one bool cell, nothing returned.
            unsafe { n.call_void(SET_CREATE_RANDOM_COPS, &[u64::from(v > 0.5)]) };
        }
        s.clock += dt.clamp(0.0, 0.1);
        let (temper, notice) = (cfg.get_choice(self.id(8)) as usize, cfg.get_choice(self.id(9)) as usize);
        let (aim, give) = (cfg.get_choice(self.id(10)) as usize, cfg.get_choice(self.id(11)) as usize);
        if on && !s.broken && (temper + notice + aim + give > 0) && s.clock >= s.scan_at {
            s.scan_at = s.clock + SCAN_EVERY;
            let st = &mut *s;
            // a fault inside the title's natives ends the scans for this run instead of the game
            if let Err((signal, at)) = self.host.memory_ext().run_guarded(|| self.scan(st, [temper, notice, aim, give])) {
                st.broken = true;
                self.host.log(LogLevel::Warn, &format!("the scan of people nearby faulted (signal {signal} at {at:#x}); everything done per person is off until the next start"));
            }
        }
        if !s.said {
            s.said = true;
            let missing = PEOPLE.iter().chain(&TRAFFIC).chain(&PARKED).chain(&[SET_GUN_DAMAGE, SET_MELEE_DAMAGE, SET_CREATE_RANDOM_COPS]).filter(|h| !n.exists(**h)).count();
            let scan = SCAN.iter().filter(|h| !n.exists(**h)).count();
            self.host.log(LogLevel::Info, &format!("running {}; natives this title lacks: {missing} of 9 for the streets, {scan} of {} for people nearby", env!("CARGO_PKG_VERSION"), SCAN.len()));
        }
    }
}

declare_mod!(Npcs);
