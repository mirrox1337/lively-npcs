-- Lively NPCs for VISE (Luau): more (or fewer) people and traffic, thinned at night and thickened at rush hour, and what
-- the people near the player do: drivers with a character of their own, glances from those who can see the player,
-- hands that go up at gunpoint, and how well and how hard those who fight the player shoot. The VISE twin of the PengVIn
-- mod of the same name; the rules are the same. Only ordinary people of the street: never the player, the other lead,
-- story or mission characters, the dead, or animals.
-- Settings: VISE menu (F4) > Extensions & Custom Menus > Lively NPCs.
-- shortcut: VISE does not tell where the game lies in memory, so unlike the PengVIn mod this one cannot see that a
-- script of the game's asked for another number of people; read it (0x6DD5880 from the base) once VISE gives the base.

local MenuBridge = require("menu_bridge")
local VERSION = "1.6.0"

local LEVELS = { "50 %", "75 %", "Game's own", "125 %", "150 %", "200 %" }
local LEVEL = { 0.5, 0.75, 1.0, 1.25, 1.5, 2.0 }
local HITS = { "Half", "Game's own", "Harder (x1.5)", "Brutal (x2)" }
local HIT = { 0.5, 1.0, 1.5, 2.0 }
local TEMPERS = { "Game's own", "Calm", "Mixed: mostly calm, a few hotheads", "Aggressive" }
local NOTICES = { "Off", "Some people", "Most people" }
local AIMS = { "Game's own", "Poor shots", "Good shots", "Deadly" }
-- what multiplies how often their shots hit, and how fast they are told to fire, in hundredths of the usual
local AIM = { { 1.0, 100 }, { 0.35, 10 }, { 1.5, 120 }, { 2.5, 200 } }
local YIELDS = { "Game's own", "Some give up", "Most give up" }
local FRAMES = { "Keep them all", "Below 25 fps", "Below 30 fps", "Below 40 fps", "Below 60 fps" }
local FRAME_RATE = { 0, 25, 30, 40, 60 }

local NOTICE_M = 7.0 -- people this close (metres) may glance at you
local HANDS_MS = 10000 -- how long hands are told to stay up at a time; the game allows twenty seconds at most
local AIM_MS = 1500 -- how long a changed aim holds at a time: past the next look around, also in slow frames
local LOOK_EVERY = 0.5 -- seconds
local SAY_FIRST, SAY_EVERY = 60, 600
local MOST = 32 -- people, and vehicles, gone through at a time
local DOWN = 20 -- someone shot to the ground often has a little health left, and is not dead to the game
local CAP = 2.5 -- room for the most traffic the settings can come to
local HANDS_UP, GIVES_UP_BY_ITSELF = 97, 106 -- as GET_SCRIPT_TASK_STATUS counts tasks
local LOOKING = 0x7365FCE7

-- The settings, kept in vise.storage: toggles as booleans, choices as the index of the chosen option.
local SETTINGS = {
	{ "on", "Lively NPCs", "Turns everything below on or off.", true },
	{ "people", "People on the streets", "How many people walk and stand around.", 5, LEVELS },
	{ "traffic", "Traffic", "How many vehicles drive around.", 4, LEVELS },
	{ "parked", "Parked vehicles", "How many vehicles stand parked.", 3, LEVELS },
	{ "clock", "Follow the time of day", "Thinner late and early, half as busy from 01 to 04, busier at rush hour. If you chose more than the game's own, never fewer than that.", true },
	{ "rain", "Follow the weather", "Rain empties the pavements and thins the traffic a little. If you chose more than the game's own, never fewer than that.", true },
	{ "heat", "Follow your wanted level", "People clear the streets as the stars rise: 15 % fewer people and 8 % less traffic with each.", true },
	{ "frames", "When the game gets slow", "A tenth below this frame rate, the extra people and traffic fade back to the game's own. They return once it runs well again.", 3, FRAMES },
	{ "temper", "Drivers", "Each driver near you gets a character of their own: how well and how pushily they drive. They keep it until they are gone.", 3, TEMPERS },
	{ "notice", "People notice you", "People on foot who can see you may look at you for a moment as you pass.", 2, NOTICES },
	{ "give", "At gunpoint", "People on foot you aim a gun at may put their hands up, and keep them up until you lower it.", 2, YIELDS },
	{ "aim", "People who fight you", "How often the shots of police and others who fight you hit, and how fast they fire.", 1, AIMS },
	{ "gun", "NPC gun damage", "How much the shots of those who fight you hurt.", 2, HITS },
	{ "melee", "NPC punches", "How much the punches and blows of NPCs hurt.", 2, HITS },
	{ "cops", "Police patrols", "Whether police drive and walk around on their own.", true },
}
local cfg = {}
for _, s in SETTINGS do
	local v, options = vise.storage.get(s[1]), s[5]
	local good = if options then type(v) == "number" and v >= 1 and v <= #options and v % 1 == 0 else type(v) == "boolean"
	cfg[s[1]] = if good then v else s[4]
end

-- ---- the rules ------------------------------------------------------------------------------------------------------

-- How busy the hour is: quiet in the dead of night, thinner late and early, rush hours morning and afternoon. Each hour
-- passes into the next minute by minute.
local function on_the_hour(h)
	h %= 24
	if h >= 1 and h <= 4 then
		return 0.5
	elseif h == 0 or h == 5 or h == 23 then
		return 0.75
	elseif (h >= 7 and h <= 9) or (h >= 16 and h <= 18) then
		return 1.25
	end
	return 1.0
end
local function by_clock(hour, minute)
	local now = on_the_hour(hour)
	return now + (on_the_hour(hour + 1) - now) * math.min(minute, 60) / 60
end
-- How rain (the game's rain level, 0 to 1) empties the streets: `keeps` is the share still out in a downpour.
local function by_rain(rain, keeps)
	return 1 - (1 - keeps) * (if rain == rain then math.clamp(rain, 0, 1) else 0)
end
-- How a wanted level (stars, 0 to 5) empties the streets: `per_star` is the share lost with each star.
local function by_wanted(stars, per_star)
	return 1 - per_star * math.clamp(stars, 0, 5)
end
-- What multiplies the game's own number for a level, the hour and minute (nil: the clock does not matter), the shares
-- the rain and the wanted level leave, and the share of the extra that slow frames leave. 1 is the game's own.
local function density(level, hour, minute, rain, wanted, extra)
	local m = LEVEL[level] * (if hour then by_clock(hour, minute) else 1) * rain
	-- whoever asked for more gets no fewer than the game's own: the game has its nights and its rain too
	if LEVEL[level] > 1 then
		m = math.max(m, 1)
	end
	m = wanted * (if m > 1 then 1 + (m - 1) * extra else m)
	return if math.abs(m - 1) > 0.001 then m else 1
end
-- The next number for the people, in steps of an eighth: for each new one the game draws the size of every group on the
-- street again. `was` stays until `m` is well past the middle between two steps.
local function in_steps(was, m)
	return if math.abs(m - was) < 0.08 then was else math.floor(m * 8 + 0.5) / 8
end
-- Eases off what is added while frames are slow: one frame of `dt` seconds, and the frame rate to hold (0: never ease
-- off). Gives the share of the extra to keep.
local function pace(p, dt, fps)
	local slow = fps > 0 and dt * fps > 1.1 -- a tenth over the frame's time is still on time
	p.slow += ((if slow then 1 else 0) - p.slow) * 0.02 -- a lone hitch does not count for much
	-- gone in ten seconds, back in a minute; in between nothing moves, so it does not swing to and fro
	local step = if p.slow > 0.5 then 0.1 elseif p.slow < 0.2 then -1 / 60 else 0
	p.eased = math.clamp(p.eased + step * math.min(dt, 0.1), 0, 1)
	return 1 - p.eased
end
-- As good as a random number (32 bits), but always the same one for the same person; `salt` gives another.
local function own_number(who, salt)
	local h = salt
	for i = 1, 16 do
		h = bit32.band(h + string.byte(who, i), 0xFFFFFFFF)
		h = bit32.band(h + bit32.lshift(h, 10), 0xFFFFFFFF)
		h = bit32.bxor(h, bit32.rshift(h, 6))
	end
	h = bit32.band(h + bit32.lshift(h, 3), 0xFFFFFFFF)
	h = bit32.bxor(h, bit32.rshift(h, 11))
	return bit32.band(h + bit32.lshift(h, 15), 0xFFFFFFFF)
end
-- The mood on the roads: pushier late at night (23 to 04, a third more), and down to half as pushy in a downpour.
local function mood(hour, rain)
	return (if hour and (hour % 24 == 23 or hour % 24 <= 4) then 1.33 else 1) * by_rain(rain, 0.5)
end
-- A driver's character: ability 0.5 to 1 and aggressiveness 0 to 1, by the temper (2 calm, 3 mixed, 4 aggressive).
-- Mixed squares the draw, so most are calm and a few are not.
local function driver(temper, m, who)
	local u, v = own_number(who, 1) / 0xFFFFFFFF, own_number(who, 2) / 0xFFFFFFFF
	local aggressive = if temper == 2 then 0.3 * v elseif temper == 4 then 0.5 + 0.5 * v else v * v
	return 0.5 + 0.5 * u, math.clamp(aggressive * m, 0, 1)
end
-- What someone is like: how little others interest them (0 to 99), and how close you come before you catch their eye.
local function nature(who)
	return own_number(who, 3) % 100, NOTICE_M * (0.5 + 0.5 * own_number(who, 4) / 0xFFFFFFFF)
end
-- Whether someone who cares that little notices you (level 2: three in ten do, 3: seven in ten). Each wanted star adds
-- fifteen in a hundred, up to 95. Off stays off.
local function notices(level, stars, cares_little)
	local chance = ({ 0, 30, 70 })[level]
	return chance > 0 and cares_little < math.min(chance + 15 * math.clamp(stars, 0, 5), 95)
end
-- How long a glance lasts, in milliseconds: one to two seconds from afar, up to about five from right beside you.
local function glance_ms(dist, r)
	return 1000 + math.floor((1 - math.clamp(dist / NOTICE_M, 0, 1)) * 3000) + r
end
-- Whether someone at x, y, z who faces fx, fy has tx, ty, tz in view: in front of them, on about the same floor.
local function sees(x, y, z, fx, fy, tx, ty, tz)
	return (tx - x) * fx + (ty - y) * fy > 0 and math.abs(tz - z) < 2.5
end
-- Whether someone at gunpoint gives up; r is 0 to 99. Level 2: four in ten, 3: eight in ten.
local function yields(level, r)
	return r < ({ 0, 40, 80 })[level]
end

-- Who is left alone, and until when.
local function new_seen()
	return { size = 0, of = {} }
end
local function due(seen, who, now)
	local s = seen.of[who]
	return not s or now >= s[1]
end
-- Leaves `who` alone for `secs` seconds; with `more`, that much longer each time.
local function rest(seen, who, now, secs, more)
	if seen.size >= 1024 then -- those long gone
		seen.size = 0
		for w, s in seen.of do
			if now >= s[1] then
				seen.of[w] = nil
			else
				seen.size += 1
			end
		end
	end
	local s = seen.of[who]
	if not s then
		s = { 0, 0 }
		seen.of[who] = s
		seen.size += 1
	end
	s[2] += 1
	s[1] = now + secs * (if more then s[2] else 1)
end

-- What to do now with someone who gave up: "wait", "again" (the time is running out with the gun still on them), "free"
-- (their task does not go on: whatever they do now is their own affair) or "flee".
local function hold(h, now, aimed, runs, health)
	if aimed then
		h.aimed = now
	end
	if runs then
		h.ran = now
	end
	if health < h.health or now - h.aimed > 1.5 then
		return "flee"
	elseif now - h.ran > 3 then
		return "free"
	elseif aimed and runs and h.till - now < HANDS_MS / 2000 then
		h.till = now + HANDS_MS / 1000
		return "again"
	end
	return "wait"
end

-- ---- the game's answers ---------------------------------------------------------------------------------------------

local said = {}
-- A native by name and signature; nil when the game or VISE does not answer, which is said once.
local function native(name, sig, ...)
	local ok, a, b, c = pcall(vise.native.call, name, sig, ...)
	if ok then
		return a, b, c
	end
	if not said[name] then
		said[name] = true
		vise.log(string.sub("lively_npcs: goes on without " .. name .. ": " .. tostring(a), 1, 250))
	end
	return nil
end
-- Without an answer neither `yes` nor `no` holds.
local function yes(name, sig, ...)
	return native(name, sig, ...) == true
end
local function no(name, sig, ...)
	return native(name, sig, ...) == false
end
local function entity(name, sig, ...)
	local e = native(name, sig, ...)
	return if vise.native.handle_valid(e) then e else nil
end
local function place(who)
	return native("ENTITY::GET_ENTITY_COORDS", "h,b->v3", who, false)
end
local function fights(who, whom)
	return yes("PED::IS_PED_IN_COMBAT", "h,h->b", who, whom)
end
local function task_status(who, task)
	return native("TASK::GET_SCRIPT_TASK_STATUS", "h,u32,b->i32", who, task, false)
end
-- Whether someone is of the street: not of a story, and not gone. nil: no answer.
local function ambient(who)
	local t = native("ENTITY::GET_ENTITY_POPULATION_TYPE", "h->i32", who)
	return if t then t >= 1 and t <= 5 else nil
end
-- The handles in the game's own array that its GET_PED_NEARBY natives point to: how many (+0x08), the size of an entry
-- (+0x10), and the entries from +0x28. None when the array cannot be believed.
local function nearby(name, sig, me, ...)
	local out = buffer.create(16)
	native(name, sig, me, out, ...)
	local at, list, seen = buffer.readu32(out, 0) + buffer.readu32(out, 4) * 0x100000000, {}, {}
	local head = if at >= 0x10000 then vise.memory.read(at, 0x28) else nil
	if not head or buffer.readu32(head, 0x10) ~= 16 then
		return list
	end
	local count = buffer.readu32(head, 8)
	local bytes = if count >= 1 and count <= 256 then vise.memory.read(at + 0x28, math.min(count, MOST) * 16) else nil
	if not bytes then
		return list
	end
	for i = 0, buffer.len(bytes) - 16, 16 do
		local who = buffer.readstring(bytes, i, 16)
		if vise.native.handle_valid(who) and not seen[who] then
			seen[who] = true
			table.insert(list, who)
		end
	end
	return list
end

-- ---- what the mod does ----------------------------------------------------------------------------------------------

local clock, last_frame, look_at, say_at = 0, 0, 0, 0 -- the clock: seconds played, neither the pause menu nor loading
local eased = { slow = 0, eased = 0 }
local plan = { live = false, people = 1, traffic = 1, parked = 1, temper = 1, notice = 1, aim = 1, give = 1, hits = 1, stars = 0, mood = 1 }
local kept = {} -- what the game keeps, and whether it is not the game's own now
local drivers, glanced, asked = new_seen(), new_seen(), new_seen()
local looks -- whoever was told to at the latest scan
local harder, held = {}, {} -- {who, what their shots did before}; those who gave up
local broken = false -- something went wrong with the people: they are left alone until the next start
local count = { scans = 0, people = 0, street = 0, cars = 0, fighters = 0, glances = 0, looked = 0, drivers = 0, gave_up = 0, hands_up = 0, ticks = 0, missed = 0, seconds = 0, eased = 0 }

-- For a value the game keeps once set. Anything but the game's own (1) is sent each time, in case a script of the game's
-- has set it back, or with `once` only the first time; the game's own is sent once, to undo a change.
local function keep(name, want, send, once)
	local was = kept[name]
	kept[name] = want ~= 1
	if was and want == 1 or want ~= 1 and not (once and was) then
		send(want)
	end
end
local function send_melee(v)
	native("PED::SET_AI_MELEE_WEAPON_DAMAGE_MODIFIER", "f32->", v)
end
local function send_cops(v)
	native("PED::SET_CREATE_RANDOM_COPS", "b->", v == 1)
end
local function send_cap(v)
	native("VEHICLE::_SET_VEHICLE_DENSITY_MULTIPLIER_CAP", "f32->", v)
end
local function set_damage(who, v)
	native("PED::SET_PED_TO_PLAYER_WEAPON_DAMAGE_MODIFIER", "h,f32->", who, v)
end
-- Has the shots of the first `n` of those who shoot as chosen hurt as they did before.
local function as_before(n)
	for i = 1, math.min(n, #harder) do
		set_damage(harder[i][1], harder[i][2])
	end
	harder = if n < #harder then table.move(harder, n + 1, #harder, 1, {}) else {}
end
-- Gives someone who was held their own reactions back.
local function let_go(who)
	native("PED::SET_BLOCKING_OF_NON_TEMPORARY_EVENTS", "h,b->", who, false)
	native("PED::SET_PED_KEEP_TASK", "h,b->", who, false)
end
local function in_cutscene()
	return yes("ANIMSCENE::_IS_CUTSCENE_PLAYING", "->b")
end

-- Twice a second: the settings and the state of the world, what they come to, and what the game keeps.
local function make_plan(me, extra)
	local on = cfg.on
	local new = { live = false, people = 1, traffic = 1, parked = 1, temper = 1, notice = 1, aim = 1, give = 1, hits = 1, stars = 0, mood = 1 }
	if on and not in_cutscene() then
		local hour, minute
		if cfg.clock then
			hour, minute = native("CLOCK::GET_CLOCK_HOURS", "->i32") or 12, native("CLOCK::GET_CLOCK_MINUTES", "->i32") or 0
		end
		local rain = if cfg.rain then native("MISC::GET_RAIN_LEVEL", "->f32") or 0 else 0
		local stars = native("PLAYER::GET_PLAYER_WANTED_LEVEL", "h->i32", me) or 0
		local feared = if cfg.heat then stars else 0
		-- with what stays out in a downpour, and what goes with each star; parked vehicles stand where they are
		new = {
			live = true,
			people = in_steps(plan.people, density(cfg.people, hour, minute, by_rain(rain, 0.4), by_wanted(feared, 0.15), extra)),
			traffic = density(cfg.traffic, hour, minute, by_rain(rain, 0.85), by_wanted(feared, 0.08), extra),
			parked = density(cfg.parked, nil, nil, 1, 1, extra),
			temper = cfg.temper,
			mood = mood(hour, rain),
			notice = cfg.notice,
			stars = stars,
			aim = cfg.aim,
			hits = HIT[cfg.gun],
			give = cfg.give,
			partner = entity("PLAYER::_GET_PARTNER_PED", "->h"),
		}
		-- another choice counts at once, also for those who have met the one before
		if kept.temper ~= new.temper then
			kept.temper = new.temper
			drivers = new_seen()
		end
	end
	keep("melee", if on then HIT[cfg.melee] else 1, send_melee)
	keep("cops", if on and not cfg.cops then 0 else 1, send_cops)
	-- room for more traffic than the game's own. Not repeated: a limit that a script of the game's sets later stands
	keep("cap", if new.traffic > 1 or new.parked > 1 then CAP else 1, send_cap, true)
	if new.hits ~= plan.hits then
		as_before(#harder)
	end
	plan = new
end

-- An ordinary living person, neither the player's nor a story's.
local function of_the_street(who)
	return ambient(who) == true
		and who ~= plan.partner
		and yes("ENTITY::IS_ENTITY_A_PED", "h->b", who)
		and no("PED::IS_PED_A_PLAYER", "h->b", who)
		and no("ENTITY::IS_ENTITY_DEAD", "h->b", who)
		and yes("PED::IS_PED_HUMAN", "h->b", who)
end
local function health_of(who)
	return native("ENTITY::GET_ENTITY_HEALTH", "h->i32", who) or 0
end
local function on_their_feet(who)
	return health_of(who) > DOWN
		and no("PED::IS_PED_RAGDOLL", "h->b", who)
		and no("PED::IS_PED_IN_ANY_VEHICLE", "h,b,b,b->b", who, false, false, false)
end
local function is_cop(who)
	return native("PED::_IS_PED_A_COP", "h->b", who)
end
-- Whether `who` has something in the hand: 4 a gun, 7 any weapon. nil: no answer.
local function armed(who, what)
	return native("WEAPON::IS_PED_ARMED", "h,i32->b", who, what)
end
local function distance(a, b, c, x, y, z)
	return math.sqrt((a - x) ^ 2 + (b - y) ^ 2 + (c - z) ^ 2)
end

-- Whom the player points a gun at: the one a controller has locked on to, or whoever free aim is on.
local function aimed_at(me)
	local index = if armed(me, 4) then native("PLAYER::GET_PLAYER_INDEX", "->i32") else nil
	if not index then
		return nil
	end
	for _, name in { "PLAYER::GET_PLAYER_TARGET_ENTITY", "PLAYER::GET_ENTITY_PLAYER_IS_FREE_AIMING_AT" } do
		local out = buffer.create(16)
		if yes(name, "i32,buf->b", index, out) then
			local who = buffer.readstring(out, 0, 16)
			if vise.native.handle_valid(who) then
				return who
			end
		end
	end
	return nil
end
local function idle(who, task)
	local t = task_status(who, task)
	return t ~= nil and t ~= 0 and t ~= 1
end
local function may_give_up(who, me)
	local a, b, c = place(who)
	local x, y, z = place(me)
	return a ~= nil
		and x ~= nil
		and distance(a, b, c, x, y, z) < 15
		and of_the_street(who)
		and on_their_feet(who)
		and is_cop(who) == false
		and armed(who, 7) == false
		and no("PED::IS_PED_IN_COMBAT", "h,h->b", who, me)
		and no("PED::_GET_BLOCKING_OF_NON_TEMPORARY_EVENTS", "h->b", who)
		and idle(who, HANDS_UP)
		and idle(who, GIVES_UP_BY_ITSELF)
end
local function is_held(who)
	for _, h in held do
		if h.who == who then
			return true
		end
	end
	return false
end

-- Every frame, so that this comes before their own answer to the gun: whoever the player points one at may give up, and
-- those who have are kept so until it leaves them.
local function gunpoint(me)
	local now = clock
	local aimed = if plan.give > 1 then aimed_at(me) else nil
	if aimed and due(asked, aimed, now) and not is_held(aimed) then
		local able = may_give_up(aimed, me)
		-- one draw per person and twenty seconds; someone who cannot right now may in a moment
		rest(asked, aimed, now, if able then 20 else 0.5)
		if able and yields(plan.give, math.random(0, 99)) then
			table.insert(held, { who = aimed, up = false, health = health_of(aimed), aimed = now, ran = now, till = now + HANDS_MS / 1000 })
			native("PED::SET_BLOCKING_OF_NON_TEMPORARY_EVENTS", "h,b->", aimed, true)
			native("PED::SET_PED_KEEP_TASK", "h,b->", aimed, true)
			native("TASK::TASK_HANDS_UP", "h,i32,h,i32,i32->", aimed, HANDS_MS, me, -1, 0)
			count.gave_up += 1
		end
	end
	for i = #held, 1, -1 do
		local h = held[i]
		local who = h.who
		if ambient(who) == false then -- gone, or a story has taken them over
			table.remove(held, i)
			continue
		end
		local task = task_status(who, HANDS_UP)
		if task == 1 and not h.up then
			h.up = true
			count.hands_up += 1
		end
		local health = health_of(who)
		local next_ = hold(h, now, aimed == who, task == 0 or task == 1, health)
		if next_ == "again" then
			native("TASK::UPDATE_TASK_HANDS_UP_DURATION", "h,i32->", who, HANDS_MS)
		elseif next_ ~= "wait" then
			let_go(who)
			-- two in three run, the others walk off; a cutscene has its own ideas of who runs
			if next_ == "flee" and health > DOWN and not in_cutscene() then
				native("TASK::TASK_FLEE_PED", "h,h,i32,i32->", who, me, if math.random(1, 3) == 1 then 0 else 18, 0)
			end
			rest(asked, who, now, 20) -- however long they were held
			table.remove(held, i)
		end
	end
end

-- Has someone who fights the player shoot as chosen.
local function fighter(who)
	count.fighters += 1
	if plan.aim > 1 then
		-- for a while at a time, which wears off by itself; what police have for good, the game sets anew all the time
		native("PED::_SET_PED_TEMPORARY_ACCURACY", "h,f32,i32->", who, AIM[plan.aim][1], AIM_MS)
		native("PED::_SET_PED_TEMPORARY_SHOOT_RATE", "h,i32,i32->", who, AIM[plan.aim][2], AIM_MS)
	end
	if plan.hits == 1 then
		return
	end
	for _, h in harder do
		if h[1] == who then
			return
		end
	end
	-- once, and only with a gun in the hand: the game counts it for blows too
	local own = if armed(who, 4) then native("PED::GET_PED_TO_PLAYER_WEAPON_DAMAGE_MODIFIER", "h->f32", who) else nil
	if own then
		if #harder >= 300 then
			as_before(150) -- most are long gone, and whoever is not is next in line again
		end
		set_damage(who, own * plan.hits)
		table.insert(harder, { who, own })
	end
end

-- What TASK_LOOK_AT_ENTITY wants to know about its target, laid out as the game reads it: a look of `ms` milliseconds at
-- the head of `whom`.
local function look_data(whom, ms)
	local d = buffer.create(0x80)
	buffer.writef32(d, 0x08, 0.65) -- metres up from the middle of the body; before it: to the right, ahead
	buffer.writestring(d, 0x10, whom)
	buffer.writei32(d, 0x20, -1) -- no bone
	buffer.writeu32(d, 0x2C, ms)
	for i, v in { 1, 1, 1, 0, 3, 2, 2, 0, 0, 0, 3, 2, 3, 3 } do -- the game's usual limits for eyes, head and body
		buffer.writeu32(d, 0x30 + 4 * i, v)
	end
	return d
end
-- Has someone look at the player for a moment, if they notice and have a clear view.
local function glance(who, me, x, y, z)
	local cares_little, reach = nature(who)
	if not notices(plan.notice, plan.stars, cares_little) or not due(glanced, who, clock) then
		return false
	end
	local a, b, c = place(who)
	local dist = if a then distance(a, b, c, x, y, z) else math.huge
	if not (dist <= reach) then
		return false
	end
	local fx, fy = native("ENTITY::GET_ENTITY_FORWARD_VECTOR", "h->v3", who)
	if
		not fx
		or not sees(a, b, c, fx, fy, x, y, z)
		or not on_their_feet(who)
		or not yes("ENTITY::HAS_ENTITY_CLEAR_LOS_TO_ENTITY", "h,h,b,b->b", who, me, true, true)
	then
		return false
	end
	-- over the looks people give each other on their own (19 to 49 in the game's code), and under a talk's
	native("TASK::TASK_LOOK_AT_ENTITY", "h,buf,i32,i32,b,i32->", who, look_data(me, glance_ms(dist, math.random(0, 999))), 0, 31, false, 0)
	-- the more often they have looked, the longer until the next time: nobody keeps staring
	rest(glanced, who, clock, 25, true)
	looks = who
	count.glances += 1
	return true
end

-- Goes through the people and the vehicles near the player once.
local function scan(me)
	local x, y, z = place(me)
	if not x then
		return
	end
	if looks and native("TASK::_GET_LOOK_AT_STATE", "h->u32", looks) == LOOKING then
		count.looked += 1
	end
	looks = nil
	local shooters = plan.aim > 1 or plan.hits ~= 1
	local cars = nearby("PED::GET_PED_NEARBY_VEHICLES", "h,buf->", me)
	local mine = entity("PED::GET_VEHICLE_PED_IS_USING", "h,b->h", me, false)
	for _, car in cars do
		if car == mine then
			continue
		end
		for seat = -1, if shooters then 6 else -1 do
			local who = entity("VEHICLE::GET_PED_IN_VEHICLE_SEAT", "h,i32->h", car, seat)
			local wheel = seat == -1 and plan.temper > 1 and who and due(drivers, who, clock)
			if not who or not (shooters or wheel) or not of_the_street(who) then
				continue
			end
			if fights(who, me) then
				if shooters then
					fighter(who)
				end
			elseif wheel and is_cop(who) == false then
				-- the same each time for the same one, apart from the mood of the hour
				rest(drivers, who, clock, 600)
				local ability, aggressive = driver(plan.temper, plan.mood, who)
				native("PED::SET_DRIVER_ABILITY", "h,f32->", who, ability)
				native("PED::SET_DRIVER_AGGRESSIVENESS", "h,f32->", who, aggressive)
				count.drivers += 1
			end
		end
	end
	local people = nearby("PED::GET_PED_NEARBY_PEDS", "h,buf,i32->", me, -1)
	local may_glance = plan.notice > 1 -- one at a time: a whole crowd that turns at once looks like a drill
	for _, who in people do
		if not of_the_street(who) then
			continue
		end
		count.street += 1
		if is_held(who) then
			continue
		end
		if fights(who, me) then
			fighter(who)
		elseif may_glance and glance(who, me, x, y, z) then
			may_glance = false
		end
	end
	count.scans += 1
	count.people += #people
	count.cars += #cars
end

local function say()
	local c = count
	local n = math.max(c.scans, 1)
	vise.log(string.format(
		"lively_npcs: %d min: on average %.1f people on foot nearby, %.1f of the street, %.1f vehicles, %.1f who fight you; %d glances, %d seen; %d drivers given a character",
		clock // 60, c.people / n, c.street / n, c.cars / n, c.fighters / n, c.glances, c.looked, c.drivers
	))
	vise.log(string.format(
		"lively_npcs: %d gave up at gunpoint, %d with hands seen up; %.0f ms a frame, %.1f %% without a turn for the mod; the extra eased off %.0f %% of the time",
		c.gave_up, c.hands_up, 1000 * c.seconds / math.max(c.ticks, 1), 100 * c.missed / math.max(c.missed + c.ticks, 1), 100 * c.eased / math.max(clock, 1)
	))
end

-- ---- the menu page and the frame ------------------------------------------------------------------------------------

local bridge = MenuBridge.new()
local page = bridge:add_menu("lively_npcs", "Lively NPCs", "Busier streets and livelier people.")
for _, s in SETTINGS do
	local key, label, about, options = s[1], s[2], s[3], s[5]
	if options then
		local function shown()
			return label .. ": " .. options[cfg[key]]
		end
		page:add_action(key, shown(), about .. " Press for the next option.", function()
			cfg[key] = cfg[key] % #options + 1
			vise.storage.set(key, cfg[key])
			page:set_label(key, shown())
		end)
	else
		page:add_toggle(key, label, about, cfg[key], function(on)
			cfg[key] = on
			vise.storage.set(key, on)
		end)
	end
end
bridge:sync(true)

vise.on_tick(function(dt)
	bridge:poll()
	if bridge:is_dirty() then
		bridge:sync(false)
	end
	if not vise.native.available() then
		return
	end
	-- some frames pass without a tick, as just after loading: the time is theirs too
	local frame = native("MISC::GET_FRAME_COUNT", "->i32") or last_frame + 1
	local frames = math.clamp(frame - last_frame, 1, 1000)
	last_frame = frame
	local me = entity("PLAYER::PLAYER_PED_ID", "->h")
	if not me or yes("MISC::_GET_PAUSE_STATE_FLAGS", "->b") then
		return
	end
	if say_at == 0 then
		say_at = SAY_FIRST
		vise.log("lively_npcs: running " .. VERSION)
	end
	local frame_s = math.clamp(dt / frames, 0, 0.1)
	dt = math.clamp(dt, 0, 0.1)
	clock += dt
	local extra = pace(eased, frame_s, FRAME_RATE[cfg.frames])
	if frames < 30 then -- more than that is a loading screen
		count.missed += frames - 1
	end
	count.ticks += 1
	count.seconds += frame_s
	if extra < 1 then
		count.eased += dt
	end
	local look = clock >= look_at
	if look then
		look_at = clock + LOOK_EVERY
		make_plan(me, extra)
	end
	-- these hold for one frame only: sent every frame, and nothing needs undoing
	if plan.people ~= 1 then
		native("PED::SET_PED_DENSITY_MULTIPLIER_THIS_FRAME", "f32->", plan.people)
	end
	if plan.traffic ~= 1 then
		native("VEHICLE::SET_RANDOM_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME", "f32->", plan.traffic)
	end
	if plan.parked ~= 1 then
		native("VEHICLE::SET_PARKED_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME", "f32->", plan.parked)
	end
	if not broken then
		local ok, why = pcall(function()
			if plan.give > 1 or #held > 0 then
				gunpoint(me)
			end
			if look and plan.live then
				scan(me)
			end
		end)
		if not ok then
			broken = true
			-- nobody is left standing there who reacts to nothing
			for _, h in held do
				let_go(h.who)
			end
			held = {}
			vise.log(string.sub("lively_npcs: people nearby are left alone until the next start: " .. tostring(why), 1, 250))
		end
	end
	if look and plan.live and clock >= say_at then
		say_at = clock + SAY_EVERY
		say()
	end
end)

-- a reload or a removal gives back all that was changed
if type(vise.on_unload) == "function" then
	vise.on_unload(function(reason)
		if reason == "shutdown" then -- the game closes: no native answers any more
			return
		end
		for _, h in held do
			let_go(h.who)
		end
		as_before(#harder)
		keep("melee", 1, send_melee)
		keep("cops", 1, send_cops)
		keep("cap", 1, send_cap)
	end)
end

-- for the tests
if LIVELY_NPCS_TEST then
	LIVELY_NPCS_TEST.logic = {
		by_clock = by_clock, by_rain = by_rain, by_wanted = by_wanted, density = density, in_steps = in_steps, pace = pace,
		own_number = own_number, mood = mood, driver = driver, nature = nature, notices = notices, glance_ms = glance_ms,
		sees = sees, yields = yields, new_seen = new_seen, due = due, rest = rest, look_data = look_data,
	}
	LIVELY_NPCS_TEST.cfg = cfg
	LIVELY_NPCS_TEST.settings = SETTINGS
end
