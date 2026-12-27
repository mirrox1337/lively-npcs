//! Lively NPCs for PengVIn: more (or fewer) people and traffic, thinned at night and thickened at rush hour, and what
//! the people near the player do: drivers with a character of their own, glances from those who can see the player,
//! hands that go up at gunpoint, and how well and how hard those who fight the player shoot.
//! Only ordinary people of the street: never the player, the other lead, story or mission characters, the dead, or
//! animals. The numbers are in `logic`.

pub mod logic;
#[cfg(test)]
mod tests;

use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

use logic::{AIM_NAMES, FRAME_NAMES, FRAME_RATES, HIT_NAMES, HITS, LEVEL_NAMES, NOTICE_NAMES, Next, TEMPER_NAMES, Who, YIELD_NAMES};
use pengvin_mod::{Host, LogLevel, NativeMod, declare_mod};

macro_rules! natives {
    ($($name:ident = $hash:literal;)*) => {
        $(const $name: u64 = $hash;)*
        const ALL: &[u64] = &[$($hash),*];
    };
}
// What this mod asks and tells the title, by the hashes of title 1.0.2.1. The arguments are as the title's own code
// takes them: an entity is two cells, anything else one.
natives! {
    // the streets: the densities hold for one frame, the other two until told otherwise
    SET_PED_DENSITY = 0x20E1_0293_D13A_DD21; // (float): the title multiplies its other numbers for people by this one
    SET_RANDOM_VEHICLE_DENSITY = 0x6F1E_15F3_E06E_2BBB; // (float): when it is set twice in a frame, the lower counts
    SET_PARKED_VEHICLE_DENSITY = 0xC729_E2B5_0120_5689; // (float): the same
    SET_VEHICLE_DENSITY_CAP = 0x5500_241F_DEFF_E663; // (float): both are cut to this, which is 1.0 from the start
    SET_CREATE_RANDOM_COPS = 0xFDB2_AC92_EFD1_974D; // (bool)
    GET_CLOCK_HOURS = 0x3D4E_6E66_37D3_0DF7;
    GET_CLOCK_MINUTES = 0x47DC_2440_B1E9_DDCE;
    GET_RAIN_LEVEL = 0x3ECF_DDB4_6CE4_A0B3; // -> float, 0 to 1
    GET_PLAYER_WANTED_LEVEL = 0xF674_0262_543A_CD06; // (player ped) -> stars
    IS_CUTSCENE_PLAYING = 0x5729_0336_25ED_A6F2;
    GET_PAUSE_STATE_FLAGS = 0x720E_1FEE_B8C2_F549; // -> 0 unless the game is paused
    // how hard and how well people hit
    SET_MELEE_DAMAGE = 0x22BE_8DAB_99B9_F212; // (float)
    GET_DAMAGE_TO_PLAYER = 0xF51D_11EB_6C91_8352; // (ped) -> float: how much all that this one does hurts a player
    SET_DAMAGE_TO_PLAYER = 0xEE48_4EF5_2885_1B79; // (ped, float)
    SET_TEMPORARY_ACCURACY = 0x7C3F_6121_E0BB_481D; // (ped, float, milliseconds): multiplies how often they hit
    SET_TEMPORARY_SHOOT_RATE = 0x8667_064C_C3AD_657D; // (ped, hundredths of the usual, milliseconds)
    IS_PED_IN_COMBAT = 0x9959_D871_B7A6_0E03; // (ped, with whom)
    // who is nearby
    PLAYER_PED_ID = 0x6471_F11F_F69D_8A77;
    GET_SECONDARY_PLAYER_PED = 0xDA47_D31E_9BE2_9968; // the other lead
    GET_PED_NEARBY_PEDS = 0x8173_B594_DC07_0A03; // (ped, out, 0xFFFFFFFF): people on foot, see `logic::handles`
    GET_PED_NEARBY_VEHICLES = 0x05DE_F27D_3007_9634; // (ped, out)
    GET_ENTITY_POPULATION_TYPE = 0x4928_47A4_521D_779D; // (entity) -> 1 to 5: of the street; 0: gone
    IS_ENTITY_A_PED = 0xD225_B15A_307E_896E;
    IS_PED_A_PLAYER = 0x7393_4974_EDAC_B3CB;
    IS_ENTITY_DEAD = 0x18AF_B445_82A4_E077;
    IS_PED_HUMAN = 0x566D_8862_467F_F9E2;
    IS_PED_A_COP = 0xCC53_2654_BF7A_E433;
    GET_ENTITY_HEALTH = 0x158C_3F08_7DC9_7878;
    IS_PED_RAGDOLL = 0xA7E3_A4AA_B81B_1688;
    GET_ENTITY_COORDS = 0x6C66_0BB2_5792_A0F9; // (entity, 0) -> vector
    GET_ENTITY_FORWARD_VECTOR = 0xA44F_6468_DBED_263F; // (entity) -> vector
    IS_PED_IN_ANY_VEHICLE = 0xE2DA_35F4_6685_4298; // (ped, 0, 0, 0)
    GET_VEHICLE_PED_IS_USING = 0xE5D1_5782_9F6B_52FE; // (ped, 0) -> vehicle
    GET_PED_IN_VEHICLE_SEAT = 0x8F49_AC99_44BF_22DD; // (vehicle, seat: -1 the driver's) -> ped
    SET_DRIVER_ABILITY = 0xFBD0_3A3C_4E6A_0057; // (ped, 0 to 1)
    SET_DRIVER_AGGRESSIVENESS = 0x35EF_B1C3_58CE_09F7; // (ped, 0 to 1)
    // glances
    HAS_CLEAR_LOS_TO_ENTITY = 0xD2DC_5E53_0320_0848; // (from, to, 1, 1) -> whether no wall is between their heads
    TASK_LOOK_AT_ENTITY = 0x794E_332B_FAC1_C285; // (ped, pointer to a `logic::LookAt`, 0, priority, 0, 0)
    GET_LOOK_AT_STATE = 0x7B1C_A189_12F3_91E0; // (ped) -> `LOOKING` while such a look goes on
    // gunpoint
    GET_PLAYER_INDEX = 0x26A8_372B_B81C_7A4F;
    GET_PLAYER_TARGET_ENTITY = 0x6637_598F_5199_C222; // (player index, out) -> bool: whom a controller has locked on to
    GET_ENTITY_PLAYER_IS_FREE_AIMING_AT = 0xF47C_F152_597E_83EE; // (player index, out) -> bool
    IS_PED_ARMED = 0xF5C1_568E_3496_F097; // (ped, what is in the hand: 4 a gun, 7 any weapon)
    GET_SCRIPT_TASK_STATUS = 0x79CD_772A_880E_4147; // (ped, which task, 0) -> 0: about to begin, 1: goes on
    GET_BLOCKING_OF_EVENTS = 0x0FCD_5772_D974_C514; // (ped) -> bool: whether nothing around them makes them react
    SET_BLOCKING_OF_EVENTS = 0x9268_240B_6075_56B2; // (ped, bool)
    SET_PED_KEEP_TASK = 0xF043_FD10_68E2_C789; // (ped, bool)
    TASK_HANDS_UP = 0x8658_06EF_0D15_4CE6; // (ped, milliseconds, facing whom, 0xFFFFFFFF, 0)
    UPDATE_HANDS_UP_DURATION = 0x876C_37CB_5670_3502; // (ped, milliseconds from now)
    TASK_FLEE_PED = 0x9202_8316_02BA_E8A5; // (ped, from whom, how: 0 walks off, 18 runs; 0)
}
const LOOKING: i32 = 0x7365_FCE7;
const HANDS_UP: u64 = 97; // as GET_SCRIPT_TASK_STATUS counts tasks
const GIVES_UP_BY_ITSELF: u64 = 106; // the title's own answer to a gun
// Where this build of the title (1.0.2.1) keeps three of its numbers, counted from its base.
const BUILD: u32 = 0x6AF7_83D4;
const PEOPLE_NOW: usize = 0x6DD_5880; // from SET_PED_DENSITY; 1.0 anew each frame
const TRAFFIC_CAP: usize = 0xA4A_7D1C; // from SET_VEHICLE_DENSITY_CAP, which sets the next one too
const PARKED_CAP: usize = 0xA4A_7D24; // scripts can also set this one alone

const LOOK_EVERY: f64 = 0.5; // seconds
const SAY_FIRST: f64 = 60.0;
const SAY_EVERY: f64 = 600.0;
const MOST: usize = 32; // people, and vehicles, gone through at a time
const AIM_MS: u64 = 1500; // how long a changed aim holds at a time: past the next look around, also in slow frames
const DOWN: i32 = 20; // someone shot to the ground often has a little health left, and is not dead to the title

/// The title stores through out pointers aligned, so out cells are 16-aligned.
#[repr(align(16))]
struct Out([u64; 2]);

/// What the settings, the hour, the weather, the wanted level and any cutscene come to: see `Npcs::plan`.
#[derive(Default)]
struct Plan {
    live: bool, // on, and no cutscene directs the people
    people: Option<f32>,
    traffic: Option<f32>,
    parked: Option<f32>,
    fps: f32,
    temper: usize,
    mood: f32,
    notice: usize,
    stars: i32,
    aim: usize,
    hits: f32,
    give: usize,
    partner: Option<Who>,
}

/// For the log.
#[derive(Default)]
struct Count {
    scans: u32,
    people: usize,
    most: usize,
    street: u32,
    cars: usize,
    fighters: u32,
    glances: u32,
    looked: u32,
    drivers: u32,
    gave_up: u32,
    hands_up: u32,
    ticks: u32,
    missed: u32, // frames without a tick: the densities are the title's own in them
    frames_s: f64,
    held_back_s: f64,
    asked_less_s: f64,
}

#[derive(Default)]
struct State {
    clock: f64, // seconds played: neither the pause menu nor loading
    frame: u32, // the title's number for the latest one
    look_at: f64,
    say_at: f64,
    seed: u64,
    pace: logic::Pace,
    plan: Plan,
    // what the game keeps, and whether it is not the game's own now
    melee: bool,
    cops: bool,
    capped: bool,
    cap: f32, // the latest one sent
    people: f32, // the latest number sent
    drivers: logic::Seen,
    glanced: logic::Seen,
    looks: Option<Who>, // whoever was told to at the latest scan
    harder: Vec<(Who, f32)>, // those whose shots hurt as chosen, and how much they did before
    asked: logic::Seen, // to give up
    held: Vec<logic::Held>,
    broken: bool, // something went wrong with the people: they are left alone until the next start
    count: Count,
}

struct Npcs {
    host: Host,
    state: Mutex<State>,
    ids: [AtomicU32; 15],
}

/// The title's answers. All of it on its script thread: see `tick`.
impl Npcs {
    /// `None` when the title lacks the native or faulted in it; the host catches that.
    fn call(&self, hash: u64, args: &[u64]) -> Option<[u64; 2]> {
        // SAFETY: on the title's script thread, with the arguments listed at `natives`.
        unsafe { self.host.natives().call::<2>(hash, args) }
    }
    fn set(&self, hash: u64, v: f32) { self.call(hash, &[v.to_bits().into()]); }
    fn int(&self, hash: u64, args: &[u64]) -> Option<i32> { self.call(hash, args).map(|r| r[0] as i32) }
    fn float(&self, hash: u64, args: &[u64]) -> Option<f32> { self.call(hash, args).map(|r| f32::from_bits(r[0] as u32)) }
    fn yes(&self, hash: u64, args: &[u64]) -> bool { self.call(hash, args).is_some_and(|r| r[0] & 0xFF != 0) }
    /// Whether the title says no: without an answer, neither this nor `yes` holds.
    fn no(&self, hash: u64, args: &[u64]) -> bool { self.call(hash, args).is_some_and(|r| r[0] & 0xFF == 0) }
    fn entity(&self, hash: u64, args: &[u64]) -> Option<Who> { self.call(hash, args).map(|r| (r[0], r[1])).filter(|h| (h.0 | h.1) != 0) }
    fn vector(&self, hash: u64, args: &[u64]) -> Option<[f32; 3]> {
        self.call(hash, args).map(|r| [r[0] as u32, (r[0] >> 32) as u32, r[1] as u32].map(f32::from_bits))
    }
    /// The answer of a native that also writes two cells where it is told to, and those cells.
    fn out(&self, hash: u64, before: &[u64], after: &[u64]) -> (bool, Who) {
        let mut out = Out([0; 2]);
        let to = out.0.as_mut_ptr();
        let yes = self.yes(hash, &[before, &[to as u64], after].concat());
        // SAFETY: our own two cells, which the title may have written behind the compiler's back.
        (yes, unsafe { (to.read_volatile(), to.add(1).read_volatile()) })
    }
    fn nearby(&self, hash: u64, me: Who, after: &[u64]) -> Vec<Who> {
        let (_, (array, _)) = self.out(hash, &[me.0, me.1], after);
        // SAFETY: the host checks the address, and any eight bytes are a number.
        logic::handles(|at| unsafe { self.host.memory().read_val(at) }, array as usize, MOST)
    }
    fn peek(&self, offset: usize) -> Option<f32> {
        if self.host.title_timestamp() != BUILD {
            return None;
        }
        // SAFETY: the host checks the address, and any four bytes are a float.
        unsafe { self.host.memory().read_val(self.host.title_base() + offset) }
    }

    fn place(&self, who: Who) -> Option<[f32; 3]> { self.vector(GET_ENTITY_COORDS, &[who.0, who.1, 0]) }
    fn fights(&self, who: Who, whom: Who) -> bool { self.yes(IS_PED_IN_COMBAT, &[who.0, who.1, whom.0, whom.1]) }
    fn ambient(&self, who: Who) -> Option<bool> { self.int(GET_ENTITY_POPULATION_TYPE, &[who.0, who.1]).map(|t| (1..=5).contains(&t)) }
    /// An ordinary living person, neither the player's nor a story's.
    fn of_the_street(&self, s: &State, who: Who) -> bool {
        let e = [who.0, who.1];
        self.ambient(who) == Some(true) && Some(who) != s.plan.partner && self.yes(IS_ENTITY_A_PED, &e) && self.no(IS_PED_A_PLAYER, &e) && self.no(IS_ENTITY_DEAD, &e) && self.yes(IS_PED_HUMAN, &e)
    }
    fn on_their_feet(&self, who: Who) -> bool {
        let e = [who.0, who.1];
        self.int(GET_ENTITY_HEALTH, &e).is_some_and(|h| h > DOWN) && self.no(IS_PED_RAGDOLL, &e) && self.no(IS_PED_IN_ANY_VEHICLE, &[who.0, who.1, 0, 0, 0])
    }
    /// Whom the player points a gun at: the one a controller has locked on to, or whoever free aim is on.
    fn aimed_at(&self, me: Who) -> Option<Who> {
        if !self.yes(IS_PED_ARMED, &[me.0, me.1, 4]) {
            return None;
        }
        let index = self.int(GET_PLAYER_INDEX, &[])? as u32;
        [GET_PLAYER_TARGET_ENTITY, GET_ENTITY_PLAYER_IS_FREE_AIMING_AT].into_iter().find_map(|hash| match self.out(hash, &[index.into()], &[]) {
            (true, who) if who != (0, 0) => Some(who),
            _ => None,
        })
    }
}

/// What the mod does.
impl Npcs {
    fn id(&self, i: usize) -> u32 { self.ids[i].load(Ordering::Relaxed) }

    /// Twice a second: the settings and the state of the world, what they come to, and what the game keeps.
    fn plan(&self, s: &mut State, extra: f32) {
        use logic::{by_rain, by_wanted, density, in_steps, keep};
        let cfg = self.host.config();
        let switch = |i: usize| cfg.get_bool(self.id(i));
        let choice = |i: usize| cfg.get_choice(self.id(i)) as usize;
        let hit = |i: usize| HITS[choice(i).min(HITS.len() - 1)];
        let on = switch(0);
        let mut plan = Plan { hits: 1.0, fps: FRAME_RATES[choice(14).min(FRAME_RATES.len() - 1)], ..Plan::default() };
        if on && !self.yes(IS_CUTSCENE_PLAYING, &[]) {
            let now = |hash: u64, or: i32| self.int(hash, &[]).unwrap_or(or) as u32;
            let clock = switch(4).then(|| (now(GET_CLOCK_HOURS, 12), now(GET_CLOCK_MINUTES, 0)));
            let rain = if switch(12) { self.float(GET_RAIN_LEVEL, &[]).unwrap_or(0.0) } else { 0.0 };
            let stars = self.entity(PLAYER_PED_ID, &[]).and_then(|me| self.int(GET_PLAYER_WANTED_LEVEL, &[me.0, me.1])).unwrap_or(0);
            let feared = if switch(13) { stars } else { 0 };
            // with what stays out in a downpour, and what goes with each star; parked vehicles stand where they are
            let people = density(choice(1), clock, by_rain(rain, 0.4), by_wanted(feared, 0.15), extra).unwrap_or(1.0);
            let people = in_steps(s.plan.people.unwrap_or(1.0), people);
            plan = Plan {
                live: true,
                people: (people != 1.0).then_some(people),
                traffic: density(choice(2), clock, by_rain(rain, 0.85), by_wanted(feared, 0.08), extra),
                parked: density(choice(3), None, 1.0, 1.0, extra),
                temper: choice(8),
                mood: logic::mood(clock.map(|c| c.0), rain),
                notice: choice(9),
                stars,
                aim: choice(10),
                hits: hit(5),
                give: choice(11),
                partner: self.entity(GET_SECONDARY_PLAYER_PED, &[]),
                ..plan
            };
        }
        if let Some(v) = keep(&mut s.melee, if on { hit(6) } else { 1.0 }) { self.set(SET_MELEE_DAMAGE, v) }
        if let Some(v) = keep(&mut s.cops, if on && !switch(7) { 0.0 } else { 1.0 }) { self.call(SET_CREATE_RANDOM_COPS, &[v as u64]); }
        self.cap(s, plan.traffic.into_iter().chain(plan.parked).fold(1.0, f32::max));
        // another choice counts at once, also for those who have met the one before
        if plan.temper != s.plan.temper {
            s.drivers = logic::Seen::default();
        }
        if plan.hits != s.plan.hits {
            self.as_before(s, usize::MAX);
        }
        s.plan = plan;
    }

    /// Room for more traffic than the title's own, unless a script of the game's has set a limit.
    fn cap(&self, s: &mut State, want: f32) {
        let a_scripts = |at: usize| self.peek(at).is_some_and(|v| v != 1.0 && !(s.capped && v == s.cap));
        if a_scripts(TRAFFIC_CAP) || a_scripts(PARKED_CAP) {
            return;
        }
        if let Some(v) = logic::keep(&mut s.capped, want) {
            self.set(SET_VEHICLE_DENSITY_CAP, v);
            s.cap = v;
        }
    }

    /// Every frame: `m` times as many people. Where a script of the game's has asked for fewer or more for this frame, it
    /// gets them, or fewer still.
    fn people(&self, s: &mut State, m: f32, dt: f64) {
        let wants = self.peek(PEOPLE_NOW).unwrap_or(1.0);
        if wants < 1.0 {
            s.count.asked_less_s += dt;
        }
        // at 1.0 the title has started the frame afresh; any other number may also be the one sent the last time
        if wants == 1.0 {
            s.people = m;
        } else if wants < 1.0 && wants != s.people {
            s.people = wants * m.min(1.0);
        } else {
            return;
        }
        self.set(SET_PED_DENSITY, s.people);
    }

    /// Every frame, so that this comes before their own answer to the gun: whoever the player points one at may give up,
    /// and those who have are kept so until it leaves them.
    fn gunpoint(&self, s: &mut State) {
        let now = s.clock;
        let me = self.entity(PLAYER_PED_ID, &[]);
        let aimed = if s.plan.give > 0 { me.and_then(|me| self.aimed_at(me)) } else { None };
        if let Some(who) = aimed && let Some(me) = me && s.asked.due(who, now) && !s.held.iter().any(|h| h.who == who) {
            let able = self.may_give_up(s, who, me);
            // one draw per person and twenty seconds; someone who cannot right now may in a moment
            s.asked.rest(who, now, |_| if able { 20.0 } else { 0.5 });
            if able && logic::yields(s.plan.give, logic::next(&mut s.seed)) && let Some(health) = self.int(GET_ENTITY_HEALTH, &[who.0, who.1]) {
                s.held.push(logic::Held::new(who, health, now));
                self.call(SET_BLOCKING_OF_EVENTS, &[who.0, who.1, 1]);
                self.call(SET_PED_KEEP_TASK, &[who.0, who.1, 1]);
                self.call(TASK_HANDS_UP, &[who.0, who.1, logic::HANDS_MS, me.0, me.1, u32::MAX.into(), 0]);
                s.count.gave_up += 1;
            }
        }
        let mut i = 0;
        while let Some(h) = s.held.get_mut(i) {
            let who = h.who;
            // gone, or a story has taken them over
            if self.ambient(who) == Some(false) {
                s.held.swap_remove(i);
                continue;
            }
            let task = self.int(GET_SCRIPT_TASK_STATUS, &[who.0, who.1, HANDS_UP, 0]);
            if task == Some(1) && !h.up {
                h.up = true;
                s.count.hands_up += 1;
            }
            let health = self.int(GET_ENTITY_HEALTH, &[who.0, who.1]).unwrap_or(0);
            let next = h.step(now, aimed == Some(who), matches!(task, Some(0 | 1)), health);
            match next {
                Next::Wait => {}
                Next::Again => { self.call(UPDATE_HANDS_UP_DURATION, &[who.0, who.1, logic::HANDS_MS]); }
                Next::Free => self.let_go(who),
                Next::Flee => {
                    self.let_go(who);
                    // two in three run, the others walk off; a cutscene has its own ideas of who runs
                    let how = if logic::next(&mut s.seed).is_multiple_of(3) { 0 } else { 18 };
                    if health > DOWN && !self.yes(IS_CUTSCENE_PLAYING, &[]) && let Some(me) = me {
                        self.call(TASK_FLEE_PED, &[who.0, who.1, me.0, me.1, how, 0]);
                    }
                }
            }
            if matches!(next, Next::Free | Next::Flee) {
                s.asked.rest(who, now, |_| 20.0); // however long they were held
                s.held.swap_remove(i);
            } else {
                i += 1;
            }
        }
    }

    fn may_give_up(&self, s: &State, who: Who, me: Who) -> bool {
        let e = [who.0, who.1];
        let idle = |task: u64| self.int(GET_SCRIPT_TASK_STATUS, &[who.0, who.1, task, 0]).is_some_and(|t| !(0..=1).contains(&t));
        self.place(who).zip(self.place(me)).is_some_and(|(a, b)| logic::distance(a, b) < 15.0)
            && self.of_the_street(s, who) && self.on_their_feet(who)
            && self.no(IS_PED_A_COP, &e) && self.no(IS_PED_ARMED, &[who.0, who.1, 7]) && self.no(IS_PED_IN_COMBAT, &[who.0, who.1, me.0, me.1])
            && self.no(GET_BLOCKING_OF_EVENTS, &e) && idle(HANDS_UP) && idle(GIVES_UP_BY_ITSELF)
    }

    /// Gives someone who was held their own reactions back.
    fn let_go(&self, who: Who) {
        self.call(SET_BLOCKING_OF_EVENTS, &[who.0, who.1, 0]);
        self.call(SET_PED_KEEP_TASK, &[who.0, who.1, 0]);
    }

    /// Goes through the people and the vehicles near the player once.
    fn scan(&self, s: &mut State) {
        let Some(me) = self.entity(PLAYER_PED_ID, &[]) else { return };
        let Some(here) = self.place(me) else { return };
        let now = s.clock;
        if let Some(who) = s.looks.take() && self.int(GET_LOOK_AT_STATE, &[who.0, who.1]) == Some(LOOKING) {
            s.count.looked += 1;
        }
        let shooters = s.plan.aim > 0 || s.plan.hits != 1.0;
        let cars = self.nearby(GET_PED_NEARBY_VEHICLES, me, &[]);
        let mine = self.entity(GET_VEHICLE_PED_IS_USING, &[me.0, me.1, 0]);
        for car in cars.iter().filter(|car| Some(**car) != mine) {
            let sits = |seat: i32| self.entity(GET_PED_IN_VEHICLE_SEAT, &[car.0, car.1, (seat as u32).into()]);
            if s.plan.temper > 0 && let Some(who) = sits(-1) && s.drivers.due(who, now) && self.of_the_street(s, who) && self.no(IS_PED_A_COP, &[who.0, who.1]) && !self.fights(who, me) {
                // the same each time for the same one, apart from the mood of the hour
                s.drivers.rest(who, now, |_| 600.0);
                let (ability, aggressive) = logic::driver(s.plan.temper, s.plan.mood, logic::own_number(who));
                self.call(SET_DRIVER_ABILITY, &[who.0, who.1, ability.to_bits().into()]);
                self.call(SET_DRIVER_AGGRESSIVENESS, &[who.0, who.1, aggressive.to_bits().into()]);
                s.count.drivers += 1;
            }
            if shooters {
                for who in (-1..7).filter_map(sits) {
                    if self.of_the_street(s, who) && self.fights(who, me) { self.fighter(s, who) }
                }
            }
        }
        let people = self.nearby(GET_PED_NEARBY_PEDS, me, &[u32::MAX.into()]);
        let mut glance = s.plan.notice > 0; // one at a time: a whole crowd that turns at once looks like a drill
        for &who in &people {
            if !self.of_the_street(s, who) {
                continue;
            }
            s.count.street += 1;
            if s.held.iter().any(|h| h.who == who) {
                continue;
            }
            if self.fights(who, me) {
                self.fighter(s, who);
            } else if glance && self.glance(s, who, me, here) {
                glance = false;
            }
        }
        let c = &mut s.count;
        (c.scans, c.people, c.most, c.cars) = (c.scans + 1, c.people + people.len(), c.most.max(people.len()), c.cars + cars.len());
    }

    /// Has someone look at the player for a moment, if they notice and have a clear view.
    fn glance(&self, s: &mut State, who: Who, me: Who, here: [f32; 3]) -> bool {
        let (cares_little, reach) = logic::nature(who);
        if !logic::notices(s.plan.notice, s.plan.stars, cares_little) || !s.glanced.due(who, s.clock) {
            return false;
        }
        let Some(at) = self.place(who) else { return false };
        let dist = logic::distance(at, here);
        let faces = dist <= reach && self.vector(GET_ENTITY_FORWARD_VECTOR, &[who.0, who.1]).is_some_and(|f| logic::sees(at, f, here));
        if !faces || !self.on_their_feet(who) || !self.yes(HAS_CLEAR_LOS_TO_ENTITY, &[who.0, who.1, me.0, me.1, 1, 1]) {
            return false;
        }
        let look = logic::look_at(me, logic::glance_ms(dist, logic::next(&mut s.seed)));
        // over the looks people give each other on their own (19 to 49 in the title's code), and under a talk's
        self.call(TASK_LOOK_AT_ENTITY, &[who.0, who.1, &raw const look as u64, 0, 31, 0, 0]);
        // the more often they have looked, the longer until the next time: nobody keeps staring
        s.glanced.rest(who, s.clock, |times| 25.0 * f64::from(times));
        s.looks = Some(who);
        s.count.glances += 1;
        true
    }

    /// Has someone who fights the player shoot as chosen.
    fn fighter(&self, s: &mut State, who: Who) {
        s.count.fighters += 1;
        if s.plan.aim > 0 {
            // for a while at a time, which wears off by itself; what police have for good, the title sets anew all the time
            let (hits, rate) = logic::AIMS[s.plan.aim.min(logic::AIMS.len() - 1)];
            self.call(SET_TEMPORARY_ACCURACY, &[who.0, who.1, hits.to_bits().into(), AIM_MS]);
            self.call(SET_TEMPORARY_SHOOT_RATE, &[who.0, who.1, rate, AIM_MS]);
        }
        // once, and only with a gun in the hand: the title counts it for blows too
        if s.plan.hits != 1.0 && !s.harder.iter().any(|h| h.0 == who) && self.yes(IS_PED_ARMED, &[who.0, who.1, 4]) && let Some(own) = self.float(GET_DAMAGE_TO_PLAYER, &[who.0, who.1]) {
            if s.harder.len() >= 300 {
                self.as_before(s, 150); // most are long gone, and whoever is not is next in line again
            }
            self.call(SET_DAMAGE_TO_PLAYER, &[who.0, who.1, (own * s.plan.hits).to_bits().into()]);
            s.harder.push((who, own));
        }
    }

    /// Has the shots of the first `n` of those who shoot as chosen hurt as they did before.
    fn as_before(&self, s: &mut State, n: usize) {
        for (who, own) in s.harder.drain(..n.min(s.harder.len())) {
            self.call(SET_DAMAGE_TO_PLAYER, &[who.0, who.1, own.to_bits().into()]);
        }
    }

    fn say(&self, s: &State) {
        let c = &s.count;
        let (each, share) = (|n: f64| n / f64::from(c.scans.max(1)), |seconds: f64| 100.0 * seconds / s.clock);
        self.host.log(LogLevel::Info, &format!(
            "{:.0} min: on average {:.1} people on foot nearby (at most {}), {:.1} of them of the street, {:.1} vehicles and {:.1} people who fight you; {} glances, {} seen under way; {} drivers given a character; {} gave up at gunpoint, {} with their hands seen up; {:.0} ms a frame, {:.1} % of them without a turn for the mod; the extra eased off {:.0} % of the time, fewer people wanted by the game itself {:.0} % of the time",
            s.clock / 60.0, each(c.people as f64), c.most, each(c.street.into()), each(c.cars as f64), each(c.fighters.into()), c.glances, c.looked, c.drivers, c.gave_up, c.hands_up,
            1000.0 * c.frames_s / f64::from(c.ticks.max(1)), 100.0 * f64::from(c.missed) / f64::from((c.missed + c.ticks).max(1)), share(c.held_back_s), share(c.asked_less_s)
        ));
    }
}

impl NativeMod for Npcs {
    fn init(host: Host) -> Result<Self, String> {
        use std::hash::BuildHasher;
        let seed = std::collections::hash_map::RandomState::new().hash_one(0u8) | 1;
        Ok(Self { host, state: Mutex::new(State { seed, ..State::default() }), ids: Default::default() })
    }

    fn register(&self, host: Host) -> Result<(), String> {
        let cfg = host.config();
        let ids = [
            cfg.register_bool("on", "Lively NPCs", "Turns everything below on or off.", true, None, 0),
            cfg.register_choice("people", "People on the streets", "How many people walk and stand around.", &LEVEL_NAMES, 4, None, 0),
            cfg.register_choice("traffic", "Traffic", "How many vehicles drive around.", &LEVEL_NAMES, 3, None, 0),
            cfg.register_choice("parked", "Parked vehicles", "How many vehicles stand parked.", &LEVEL_NAMES, 2, None, 0),
            cfg.register_bool("clock", "Follow the time of day", "Thinner late and early, half as busy from 01 to 04, busier at rush hour. If you chose more than the game's own, never fewer than that.", true, None, 0),
            cfg.register_choice("gun", "NPC gun damage", "How much the shots of those who fight you hurt.", &HIT_NAMES, 1, None, 0),
            cfg.register_choice("melee", "NPC punches", "How much the punches and blows of NPCs hurt.", &HIT_NAMES, 1, None, 0),
            cfg.register_bool("cops", "Police patrols", "Whether police drive and walk around on their own.", true, None, 0),
            cfg.register_choice("temper", "Drivers", "Each driver near you gets a character of their own: how well and how pushily they drive. They keep it until they are gone.", &TEMPER_NAMES, 2, None, 0),
            cfg.register_choice("notice", "People notice you", "People on foot who can see you may look at you for a moment as you pass.", &NOTICE_NAMES, 1, None, 0),
            cfg.register_choice("aim", "People who fight you", "How often the shots of police and others who fight you hit, and how fast they fire.", &AIM_NAMES, 0, None, 0),
            cfg.register_choice("yield", "At gunpoint", "People on foot you aim a gun at may put their hands up, and keep them up until you lower it.", &YIELD_NAMES, 1, None, 0),
            cfg.register_bool("rain", "Follow the weather", "Rain empties the pavements and thins the traffic a little. If you chose more than the game's own, never fewer than that.", true, None, 0),
            cfg.register_bool("heat", "Follow your wanted level", "People clear the streets as the stars rise: 15 % fewer people and 8 % less traffic with each.", true, None, 0),
            cfg.register_choice("frames", "When the game gets slow", "A tenth below this frame rate, the extra people and traffic fade back to the game's own. They return once it runs well again.", &FRAME_NAMES, 2, None, 0),
        ];
        for (slot, id) in self.ids.iter().zip(ids) {
            slot.store(id.ok_or("a setting could not be registered")?, Ordering::Relaxed);
        }
        Ok(())
    }

    fn tick(&self, frame: u32, dt: f64, player_ready: bool) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let s = &mut *state;
        // some frames pass without a tick, as just after loading: the time is theirs too
        let frames = frame.wrapping_sub(s.frame).clamp(1, 1000);
        let frame_s = (dt / f64::from(frames)).clamp(0.0, 0.1);
        s.frame = frame;
        if !player_ready || !self.host.natives().on_script_thread() || self.int(GET_PAUSE_STATE_FLAGS, &[]).is_some_and(|flags| flags != 0) {
            return;
        }
        if s.say_at == 0.0 {
            s.say_at = SAY_FIRST;
            let missing = ALL.iter().filter(|h| !self.host.natives().exists(**h)).count();
            self.host.log(LogLevel::Info, &format!("running {}; natives this title lacks: {missing} of {}", env!("CARGO_PKG_VERSION"), ALL.len()));
        }
        let dt = dt.clamp(0.0, 0.1);
        s.clock += dt;
        let extra = s.pace.frame(frame_s as f32, s.plan.fps);
        if frames < 30 { s.count.missed += frames - 1 } // more than that is a loading screen
        s.count.ticks += 1;
        s.count.frames_s += frame_s;
        if extra < 1.0 {
            s.count.held_back_s += dt;
        }
        let look = s.clock >= s.look_at;
        if look {
            s.look_at = s.clock + LOOK_EVERY;
            self.plan(s, extra);
        }
        // these hold for one frame only: sent every frame, and nothing needs undoing
        if let Some(m) = s.plan.people { self.people(s, m, dt) }
        if let Some(m) = s.plan.traffic { self.set(SET_RANDOM_VEHICLE_DENSITY, m) }
        if let Some(m) = s.plan.parked { self.set(SET_PARKED_VEHICLE_DENSITY, m) }
        if s.broken {
            return;
        }
        let guard = self.host.memory_ext();
        if let Err((signal, at)) = guard.run_guarded(|| {
            if s.plan.give > 0 || !s.held.is_empty() { self.gunpoint(s) }
            if look && s.plan.live { self.scan(s) }
        }) {
            s.broken = true;
            // nobody is left standing there who reacts to nothing
            let _ = guard.run_guarded(|| s.held.drain(..).for_each(|h| self.let_go(h.who)));
            self.host.log(LogLevel::Warn, &format!("going through the people nearby faulted (signal {signal} at {at:#x}); they are left alone until the next start"));
        }
        if look && s.plan.live && s.clock >= s.say_at {
            s.say_at = s.clock + SAY_EVERY;
            self.say(s);
        }
    }
}

declare_mod!(Npcs);
