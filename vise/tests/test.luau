-- Lively NPCs against a stub game and VISE's own menu_bridge: sh tests/run.sh <VISE scripts/lib folder> (from vise/).
-- run.sh puts VISE's menu_bridge.luau and the mod where the marker lines are (the CLI's require would hide `vise` from it).
-- The stub takes a native only with the arguments the game's own handler reads, and keeps every order.
local FRAME = 1 / 30
local ZERO = string.rep("\0", 16)
local function H(n) return string.pack("<I4I4I4I4", n, 1, 7, 0) end
local ME, PARTNER = H(0x10), H(0x11)

local tick, unload, store, menu_json, cmd, seq = nil, nil, {}, nil, "", 0
local logs, sent = {}, {} -- sent: {name, who, value, at}
local g -- the game
local function new_game()
	g = { now = 0, frame = 0, hour = 12, minute = 0, rain = 0, stars = 0, cutscene = false, pause = false, people = {}, cars = {},
		aimed = nil, locked = nil, my_gun = true, hands = {}, looks = {}, blocked = {}, lacks = {}, mine = nil, count = nil, entry = 16 }
end
new_game()
local all = {} -- everybody, by handle
local function person(n, over)
	local p = { h = H(n), x = 0, y = 3, z = 0, fx = 0, fy = -1, pop = 5, health = 200, damage = 1, busy = false }
	for k, v in over or {} do p[k] = v end
	all[p.h] = p
	return p
end
local function walker(n, over) local p = person(n, over) table.insert(g.people, p) return p end
local function car(n, ...) local c = { h = H(n), seats = { ... } } for _, p in c.seats do p.car = c end table.insert(g.cars, c) return c end
local function find(h) return all[h] or error("someone the game never gave") end

-- the game's arrays of who is nearby
local ARR = 0x7F0000100000
local function array(list)
	local b = buffer.create(0x28 + 16 * #list)
	buffer.writeu32(b, 8, g.count or #list)
	buffer.writeu32(b, 12, 32)
	buffer.writeu32(b, 0x10, g.entry)
	for i, e in list do buffer.writestring(b, 0x28 + 16 * (i - 1), e.h or ZERO) end
	return b
end
local memory = {}
local function point(out, at, list)
	memory[at] = array(list)
	buffer.writeu32(out, 0, at % 0x100000000)
	buffer.writeu32(out, 4, at // 0x100000000)
end

local function flag(k) return function(h) return find(h)[k] == true end end
local function order(name, f) return function(who, v, ...) table.insert(sent, { name = name, who = who, v = v, at = g.now, more = { ... } }) if f then f(who, v, ...) end end end
local N = {} -- name = {signature, the answer}
local function native(name, sig, f) N[name] = { sig, f } end
native("MISC::GET_FRAME_COUNT", "->i32", function() return g.frame end)
native("PLAYER::PLAYER_PED_ID", "->h", function() return ME end)
native("PLAYER::_GET_PARTNER_PED", "->h", function() return PARTNER end)
native("PLAYER::GET_PLAYER_INDEX", "->i32", function() return 0 end)
native("MISC::_GET_PAUSE_STATE_FLAGS", "->b", function() return g.pause end)
native("ANIMSCENE::_IS_CUTSCENE_PLAYING", "->b", function() return g.cutscene end)
native("CLOCK::GET_CLOCK_HOURS", "->i32", function() return g.hour end)
native("CLOCK::GET_CLOCK_MINUTES", "->i32", function() return g.minute end)
native("MISC::GET_RAIN_LEVEL", "->f32", function() return g.rain end)
native("PLAYER::GET_PLAYER_WANTED_LEVEL", "h->i32", function(h) assert(h == ME) return g.stars end)
native("ENTITY::GET_ENTITY_COORDS", "h,b->v3", function(h) if h == ME then return 0, 0, 0 end local p = find(h) return p.x, p.y, p.z end)
native("ENTITY::GET_ENTITY_FORWARD_VECTOR", "h->v3", function(h) local p = find(h) return p.fx, p.fy, 0 end)
native("ENTITY::GET_ENTITY_POPULATION_TYPE", "h->i32", function(h) return find(h).pop end)
native("ENTITY::IS_ENTITY_A_PED", "h->b", function(h) return not find(h).thing end)
native("PED::IS_PED_A_PLAYER", "h->b", flag("player"))
native("ENTITY::IS_ENTITY_DEAD", "h->b", flag("dead"))
native("PED::IS_PED_HUMAN", "h->b", function(h) return not find(h).animal end)
native("PED::_IS_PED_A_COP", "h->b", flag("cop"))
native("PED::IS_PED_RAGDOLL", "h->b", flag("down"))
native("ENTITY::GET_ENTITY_HEALTH", "h->i32", function(h) return find(h).health end)
native("PED::IS_PED_IN_ANY_VEHICLE", "h,b,b,b->b", function(h) return find(h).car ~= nil end)
native("PED::GET_VEHICLE_PED_IS_USING", "h,b->h", function(h) assert(h == ME) return if g.mine then g.mine.h else ZERO end)
native("VEHICLE::GET_PED_IN_VEHICLE_SEAT", "h,i32->h", function(h, seat)
	for _, c in g.cars do if c.h == h then local p = c.seats[seat + 2] return if p then p.h else ZERO end end
	error("a car the game never gave")
end)
native("PED::GET_PED_NEARBY_PEDS", "h,buf,i32->", function(h, out, n) assert(h == ME and n == -1) point(out, ARR, g.people) end)
native("PED::GET_PED_NEARBY_VEHICLES", "h,buf->", function(h, out) assert(h == ME) point(out, ARR + 0x10000, g.cars) end)
native("PED::IS_PED_IN_COMBAT", "h,h->b", function(h, whom) assert(whom == ME) return find(h).fights == true end)
native("WEAPON::IS_PED_ARMED", "h,i32->b", function(h, what) if h == ME then return g.my_gun and what == 4 end return bit32.btest(find(h).hand or 0, what) end)
local function aims(k) return function(_, out) if g[k] then buffer.writestring(out, 0, g[k].h) end return g[k] ~= nil end end
native("PLAYER::GET_ENTITY_PLAYER_IS_FREE_AIMING_AT", "i32,buf->b", aims("aimed"))
native("PLAYER::GET_PLAYER_TARGET_ENTITY", "i32,buf->b", aims("locked"))
native("TASK::GET_SCRIPT_TASK_STATUS", "h,u32,b->i32", function(h, task) if task == 97 then return if (g.hands[h] or 0) > g.now then 1 else 7 end assert(task == 106) return if find(h).giving_up then 1 else 7 end)
native("PED::_GET_BLOCKING_OF_NON_TEMPORARY_EVENTS", "h->b", function(h) return g.blocked[h] == true end)
native("PED::GET_PED_TO_PLAYER_WEAPON_DAMAGE_MODIFIER", "h->f32", function(h) return find(h).damage end)
native("ENTITY::HAS_ENTITY_CLEAR_LOS_TO_ENTITY", "h,h,b,b->b", function(h, whom, a, b) assert(whom == ME and a and b) return not find(h).walled end)
native("TASK::_GET_LOOK_AT_STATE", "h->u32", function(h) return if (g.looks[h] or 0) > g.now then 0x7365FCE7 else 0x86989176 end)
-- the orders
local function to_the_game(name, sig) native(name, sig, function(v) table.insert(sent, { name = name, v = v, at = g.now }) end) end
to_the_game("PED::SET_PED_DENSITY_MULTIPLIER_THIS_FRAME", "f32->")
to_the_game("VEHICLE::SET_RANDOM_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME", "f32->")
to_the_game("VEHICLE::SET_PARKED_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME", "f32->")
to_the_game("VEHICLE::_SET_VEHICLE_DENSITY_MULTIPLIER_CAP", "f32->")
to_the_game("PED::SET_AI_MELEE_WEAPON_DAMAGE_MODIFIER", "f32->")
to_the_game("PED::SET_CREATE_RANDOM_COPS", "b->")
native("PED::SET_DRIVER_ABILITY", "h,f32->", order("ability"))
native("PED::SET_DRIVER_AGGRESSIVENESS", "h,f32->", order("pushy"))
native("PED::_SET_PED_TEMPORARY_ACCURACY", "h,f32,i32->", order("accuracy"))
native("PED::_SET_PED_TEMPORARY_SHOOT_RATE", "h,i32,i32->", order("rate"))
native("PED::SET_PED_TO_PLAYER_WEAPON_DAMAGE_MODIFIER", "h,f32->", order("damage", function(h, v) find(h).damage = v end))
native("PED::SET_BLOCKING_OF_NON_TEMPORARY_EVENTS", "h,b->", order("block", function(h, on) g.blocked[h] = on or nil end))
native("PED::SET_PED_KEEP_TASK", "h,b->", order("keep"))
native("TASK::TASK_HANDS_UP", "h,i32,h,i32,i32->", order("hands", function(h, ms, whom, a, b)
	assert(whom == ME and a == -1 and b == 0)
	if not find(h).busy then g.hands[h] = g.now + ms / 1000 end
end))
native("TASK::UPDATE_TASK_HANDS_UP_DURATION", "h,i32->", order("longer", function(h, ms) if (g.hands[h] or 0) > g.now then g.hands[h] = g.now + ms / 1000 end end))
native("TASK::TASK_FLEE_PED", "h,h,i32,i32->", order("flee", function(h, whom, how)
	assert(whom == ME and (how == 0 or how == 18))
	if not g.blocked[h] then g.hands[h] = nil end
end))
native("TASK::TASK_LOOK_AT_ENTITY", "h,buf,i32,i32,b,i32->", order("look", function(h, d, a, priority, b, c)
	assert(buffer.len(d) == 0x80 and a == 0 and priority == 31 and b == false and c == 0)
	g.looks[h] = g.now + buffer.readu32(d, 0x2C) / 1000
end))

local KIND = { b = "boolean", f32 = "number", i32 = "number", u32 = "number", buf = "buffer", h = "string" }
vise = {
	log = function(t) assert(#t <= 256, "a line VISE would cut") table.insert(logs, t) end,
	on_tick = function(f) tick = f end,
	on_unload = function(f) unload = f end,
	storage = { get = function(k) return store[k] end, set = function(k, v) store[k] = v end },
	menu = { sync = function(j) menu_json = j return true end, poll_cmd = function() return cmd end },
	memory = { read = function(at, n)
		assert(n >= 1 and n <= 4096)
		for base, b in memory do
			if at >= base and at + n <= base + buffer.len(b) then
				local out = buffer.create(n)
				buffer.copy(out, 0, b, at - base, n)
				return out
			end
		end
		return nil
	end },
	native = {
		available = function() return true end,
		handle_valid = function(h) return type(h) == "string" and #h == 16 and h ~= ZERO end,
		call = function(name, sig, ...)
			local e, a = N[name], { ... }
			assert(e, "no " .. name)
			assert(e[1] == sig, name .. " is " .. e[1] .. ", not " .. sig)
			local kinds = string.split(string.split(sig, "->")[1], ",")
			if kinds[1] == "" then kinds = {} end
			assert(select("#", ...) == #kinds, name .. ": how many arguments")
			for i, k in kinds do
				assert(type(a[i]) == KIND[k], name .. ": argument " .. i .. " is a " .. type(a[i]))
				if k == "h" then assert(#a[i] == 16) end
				if k == "f32" then assert(a[i] == a[i] and math.abs(a[i]) < 1e6) end
				if k == "i32" or k == "u32" then assert(a[i] % 1 == 0) end
			end
			g.calls = (g.calls or 0) + 1
			if g.lacks[name] then error(name .. " is not there") end
			return e[2](...)
		end,
	},
}
LIVELY_NPCS_TEST = {}
local Bridge
-- menu_bridge goes here
math.randomseed(42)
store.people, store.traffic, store.on = 99, "x", 3 -- stored values that make no sense fall back to the defaults
do
	local function require(_name) return Bridge end
	-- the script goes here
end
local L, cfg = LIVELY_NPCS_TEST.logic, LIVELY_NPCS_TEST.cfg
local n = 0
local function check(what, ok) n += 1 if not ok then error("FAILED: " .. what, 2) end end
local function near(a, b) return math.abs(a - b) < 1e-4 end
local function frame(dt, frames) g.now += dt g.frame += frames or 1 tick(dt) end
local function run(seconds, dt) for _ = 1, math.floor(seconds / (dt or FRAME) + 0.5) do frame(dt or FRAME) end end
local function forget() sent = {} end
local function got(name, who) local c = 0 for _, s in sent do if s.name == name and (not who or s.who == who.h) then c += 1 end end return c end
local function last(name, who) for i = #sent, 1, -1 do local s = sent[i] if s.name == name and (not who or s.who == who.h) then return s.v end end return nil end
local function to(who) local c = 0 for _, s in sent do if s.who == who.h then c += 1 end end return c end
local PEOPLE, TRAFFIC = "PED::SET_PED_DENSITY_MULTIPLIER_THIS_FRAME", "VEHICLE::SET_RANDOM_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME"
local PARKED, CAPS = "VEHICLE::SET_PARKED_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME", "VEHICLE::_SET_VEHICLE_DENSITY_MULTIPLIER_CAP"
local MELEE, COPS = "PED::SET_AI_MELEE_WEAPON_DAMAGE_MODIFIER", "PED::SET_CREATE_RANDOM_COPS"
local DEFAULTS = {}
for _, s in LIVELY_NPCS_TEST.settings do DEFAULTS[s[1]] = s[4] end
-- a street of its own for each part: the mod is turned off and on in between, so that it lets go of everything
local function fresh(settings)
	cfg.on = false
	run(3)
	local now, count = g.now, g.frame
	new_game()
	g.now, g.frame = now, count
	for k, v in DEFAULTS do cfg[k] = v end
	for k, v in settings or {} do cfg[k] = v end
	run(0.6)
	forget()
end

-- ---- the rules
check("the clock, gradually", L.by_clock(2, 0) == 0.5 and L.by_clock(8, 30) == 1.25 and L.by_clock(12, 0) == 1 and L.by_clock(26, 0) == 0.5 and L.by_clock(4, 30) == 0.625 and L.by_clock(6, 30) == 1.125)
check("rain", near(L.by_rain(1, 0.4), 0.4) and L.by_rain(0, 0.4) == 1 and L.by_rain(0 / 0, 0.4) == 1 and near(L.by_rain(7, 0.4), 0.4))
check("stars", near(L.by_wanted(3, 0.15), 0.55) and near(L.by_wanted(99, 0.15), 0.25) and L.by_wanted(-4, 0.15) == 1)
check("density", L.density(3, 3, 0, 1, 1, 1) == 0.5 and L.density(5, 8, 0, 1, 1, 1) == 1.875 and L.density(3, 12, 0, 1, 1, 1) == 1 and L.density(1, 3, 0, 1, 1, 1) == 0.25)
check("who asked for more never gets fewer by night or in the rain, but a manhunt clears the streets", L.density(5, 3, 0, 0.4, 1, 1) == 1 and near(L.density(5, 3, 0, 1, 0.25, 1), 0.25))
check("slow frames take only what was added", L.density(5, nil, nil, 1, 1, 0.5) == 1.25 and L.density(5, nil, nil, 1, 1, 0) == 1 and L.density(1, 3, 0, 1, 1, 0) == 0.25)
do
	local was, steps = 1, 0
	for i = 0, 1000 do local now = L.in_steps(was, 1 + i / 1000) if now ~= was then steps += 1 end was = now end
	check("steps of an eighth, there in the end", was == 2 and steps == 8 and L.in_steps(1.125, 1.2) == 1.125)
end
check("mood", L.mood(12, 0) == 1 and L.mood(2, 0) > 1 and L.mood(23, 0) > 1 and L.mood(nil, 0) == 1 and near(L.mood(12, 1), 0.5))
do
	local sum, hot, buckets = { 0, 0, 0, 0 }, 0, table.create(100, 0)
	for i = 0, 4999 do -- handles as alike as can be
		local who = H(0x4000 + i)
		for t = 2, 4 do
			local a, p = L.driver(t, 1, who)
			assert(a >= 0.5 and a <= 1 and p >= 0 and p <= 1 and select(2, L.driver(t, 1.33, who)) <= 1)
			sum[t] += p
			if t == 3 and p > 0.8 then hot += 1 end
			assert(t ~= 2 or p <= 0.3)
		end
		local little, reach = L.nature(who)
		assert(reach >= 3.5 and reach <= 7)
		buckets[little + 1] += 1
	end
	check("drivers: calm < mixed < aggressive, a few hotheads", sum[2] < sum[3] and sum[3] < sum[4] and hot > 0 and hot < 1000)
	local lowest = 0
	for i = 1, 30 do lowest += buckets[i] end
	check("people differ evenly", math.abs(lowest / 5000 - 0.3) < 0.04)
	check("and stay who they are", L.own_number(H(5), 1) == L.own_number(H(5), 1) and L.own_number(H(5), 1) ~= L.own_number(H(5), 2))
end
check("who notices", not L.notices(1, 5, 0) and L.notices(2, 0, 29) and not L.notices(2, 0, 30) and L.notices(2, 2, 59) and not L.notices(2, 2, 60) and L.notices(3, 5, 94) and not L.notices(3, 99, 95))
check("how long", L.glance_ms(0.5, 0) > L.glance_ms(6.5, 999) and L.glance_ms(0, 999) <= 5000 and L.glance_ms(9, 0) == 1000)
check("in view", L.sees(0, 0, 0, 0, 1, 0, 4, 0) and not L.sees(0, 0, 0, 0, 1, 0, -4, 0) and not L.sees(0, 0, 0, 0, 1, 0, 2, 4))
check("yields", not L.yields(1, 0) and L.yields(2, 39) and not L.yields(2, 40) and L.yields(3, 79) and not L.yields(3, 80))
do
	local s = L.new_seen()
	L.rest(s, "a", 0, 20, true) L.rest(s, "a", 20, 20, true)
	check("longer each time", not L.due(s, "a", 59) and L.due(s, "a", 60) and L.due(s, "b", 0))
	for i = 1, 20000 do L.rest(s, i, 60 + i * 0.2, 25) end
	local size = 0 for _ in s.of do size += 1 end
	check("those long gone are forgotten, nobody at rest is", size < 1200 and size == s.size and not L.due(s, 20000, 60 + 4000 + 24))
end
do
	local d = L.look_data(H(9), 2500)
	local set = {}
	for o = 0x30, 0x7C, 4 do local v = buffer.readu32(d, o) if v ~= 0 then table.insert(set, string.format("%X=%d", o, v)) end end
	check("a look as the game reads it", near(buffer.readf32(d, 8), 0.65) and buffer.readstring(d, 0x10, 16) == H(9) and buffer.readi32(d, 0x20) == -1 and buffer.readu32(d, 0x2C) == 2500
		and table.concat(set, " ") == "34=1 38=1 3C=1 44=3 48=2 4C=2 5C=3 60=2 64=3 68=3")
end

-- ---- the menu
check("nonsense in the store gives the defaults", cfg.people == 5 and cfg.traffic == 4 and cfg.on == true)
check("the page", menu_json:find('"lively_npcs"') ~= nil and menu_json:find("People on the streets: 150 %", 1, true) ~= nil and menu_json:find("Drivers: Mixed", 1, true) ~= nil)
local function press(item, kind, value)
	seq += 1
	cmd = string.format('{"session":"t","seq":%d,"menu_id":"lively_npcs","item_id":"%s","type":"%s"%s}', seq, item, kind, if kind == "toggle" then ',"value":' .. tostring(value) else "")
	frame(FRAME)
end
press("people", "action")
check("a choice steps on, is kept and relabelled", cfg.people == 6 and store.people == 6 and menu_json:find("streets: 200 %", 1, true) ~= nil)
press("people", "action")
check("and comes round", cfg.people == 1)
press("cops", "toggle", false)
check("a switch", cfg.cops == false and store.cops == false)

-- ---- the streets
fresh()
run(1)
check("people 150 %, traffic 125 %, parked alone", last(PEOPLE) == 1.5 and last(TRAFFIC) == 1.25 and got(PARKED) == 0)
check("every frame", got(PEOPLE) == 30 and got(TRAFFIC) == 30)
check("nothing the game keeps is touched", got(MELEE) == 0 and got(COPS) == 0)
cfg.on = false forget() run(0.6)
check("off: the cap is put back", got(CAPS) == 1 and last(CAPS) == 1)
forget() run(2) check("and nothing more is sent", #sent == 0)
cfg.on = true forget() run(5)
check("room for more traffic is made once, so that a script's own limit stands", got(CAPS) == 1 and last(CAPS) == 2.5)
fresh({ traffic = 3, parked = 5 }) run(1)
check("more parked vehicles need room too", last(PARKED) == 1.5)
cfg.parked = 3 run(1) check("which is put back", last(CAPS) == 1) cfg.parked = 5 run(1) check("and made", last(CAPS) == 2.5)
g.hour = 3 g.stars = 5 run(1)
check("and stand where they are", last(PARKED) == 1.5)
fresh({ people = 3, traffic = 3 }) run(1)
check("the game's own: nothing sent", #sent == 0)
g.hour = 3 run(1)
check("night", last(PEOPLE) == 0.5 and last(TRAFFIC) == 0.5)
cfg.clock = false run(0.6) forget() run(1)
check("unless the clock does not count", got(PEOPLE) == 0)
g.rain = 1 run(1)
check("a downpour, in steps", last(PEOPLE) == 0.375 and near(last(TRAFFIC), 0.85))
cfg.rain = false g.stars = 5 run(1)
check("a manhunt", last(PEOPLE) == 0.25 and near(last(TRAFFIC), 0.6))
cfg.heat = false run(0.6) forget() run(1)
check("unless the stars do not count", got(PEOPLE) == 0 and got(TRAFFIC) == 0)
fresh({ melee = 4, cops = false }) run(2)
check("what the game keeps is repeated", got(MELEE) >= 3 and last(MELEE) == 2 and last(COPS) == false)
g.cutscene = true forget() run(2)
check("a cutscene has the game's own streets, but keeps the punches", got(PEOPLE) <= 15 and got(MELEE) >= 3 and last(CAPS) == 1)
cfg.on = false forget() run(2)
check("and put back once", got(MELEE) == 1 and last(MELEE) == 1 and got(COPS) == 1 and last(COPS) == true)
fresh() g.pause = true forget() run(2)
check("nothing in the pause menu", #sent == 0)

-- ---- slow frames
fresh({ people = 6 })
run(20, 0.045)
check("22 fps: nothing extra is left", (last(PEOPLE) or 0) and got(PEOPLE) > 0)
forget() run(5, 0.045)
check("really nothing", got(PEOPLE) == 0 and got(TRAFFIC) == 0)
g.cutscene = true run(90, 0.045) g.cutscene = false forget() run(2, 0.045)
check("a cutscene does not bring it back", got(PEOPLE) == 0)
run(75) check("good frames do", last(PEOPLE) == 2)
for _ = 1, 600 do frame(0.066, 2) end
check("frames without a tick are not slow ones", last(PEOPLE) == 2)
cfg.frames = 1 run(30, 0.06)
check("keep them all", last(PEOPLE) == 2)
fresh() run(30, 0.06) fresh() run(80)

-- ---- drivers
fresh()
do
	local d, passenger, taxi, cop, story, angry = person(100), person(101), person(102), person(103, { cop = true }), person(104, { pop = 7 }), person(105, { fights = true })
	car(200, d, passenger) car(201, cop) car(202, story) car(203, angry)
	g.mine = car(204, taxi)
	run(5)
	check("whoever drives gets a character, once", got("ability", d) == 1 and got("pushy", d) == 1 and to(passenger) == 0)
	check("not the player's own driver, police, stories or fighters", to(taxi) + to(cop) + to(story) + to(angry) == 0)
	local was = last("pushy", d)
	g.cutscene = true run(2) g.cutscene = false forget() run(2)
	check("a cutscene changes nobody", got("pushy", d) == 0)
	cfg.temper = 4 run(1)
	check("another setting counts at once", got("pushy", d) == 1 and last("pushy", d) >= 0.5)
	cfg.temper = 3 run(1)
	check("the same person", last("pushy", d) == was)
	forget() run(610)
	check("told again after ten minutes, the same", got("pushy", d) == 1 and last("pushy", d) == was)
end

-- ---- glances
local function curious(level, stars, from) for i = from or 1000, 9999 do local little, reach = L.nature(H(i)) if L.notices(level, stars, little) and reach > 5 then return i end end error("nobody") end
fresh()
do
	-- somebody new each time: those who have looked rest
	local id = 1000
	local function someone() id = curious(2, 0, id + 1) return id end
	local w = walker(someone())
	run(1)
	check("someone who faces the player looks", got("look", w) == 1)
	run(24) check("not again at once", got("look", w) == 1)
	run(110) check("and ever more seldom", got("look", w) == 3)
	for what, over in { ["back turned"] = { fy = 1 }, ["behind a wall"] = { walled = true }, ["on the ground"] = { down = true }, ["far away"] = { y = 9 }, ["shot down"] = { health = 15 },
		["a story's"] = { pop = 7 }, ["gone"] = { pop = 0 }, ["dead"] = { dead = true }, ["a dog"] = { animal = true }, ["a player"] = { player = true }, ["a thing"] = { thing = true }, ["fights"] = { fights = true } } do
		fresh() local p = walker(someone(), over) run(2)
		check("no look: " .. what, to(p) == 0)
	end
	fresh({ notice = 1 }) w = walker(someone()) run(5) check("off", to(w) == 0)
	fresh({ notice = 3 }) g.stars = 5
	for i = 1, 20 do walker(3000 + i) end
	run(0.5) check("one at a time", got("look") == 1)
	run(20) check("but many in the end", got("look") >= 15)
	fresh() for i = 1, 40 do walker(3000 + i, { y = 50 }) end g.people[33] = person(someone()) run(2)
	check("thirty-two at a time", got("look") == 0)
	fresh() for i = 1, 40 do walker(someone()) end g.count = 9999 run(2) check("a count out of reason", got("look") == 0)
	fresh() walker(someone()) g.entry = 24 run(2) check("entries of another size", got("look") == 0)
	fresh() walker(someone()) g.people[2] = {} g.people[3] = g.people[1] run(1) check("empty and repeated entries", got("look") == 1)
end

-- ---- gunpoint
local function gives_up(over, settings)
	local p
	for i = 1, 40 do -- a draw decides
		fresh(settings or { give = 3 })
		p = walker(curious(2, 0, 5000 + 40 * i), over)
		g.aimed = p run(0.2)
		if got("hands", p) > 0 then break end
	end
	return p
end
do
	local p = gives_up()
	check("hands up, and reacting to nothing", got("hands", p) == 1 and g.blocked[p.h] and last("keep", p) == true)
	run(60)
	check("someone who is held does not look about", got("look", p) == 0)
	check("for as long as the gun is on them", g.hands[p.h] > g.now and got("hands", p) == 1 and got("longer", p) >= 5 and got("longer", p) <= 15)
	g.aimed = nil run(1) check("a slip of the aim is forgiven", got("flee", p) == 0) run(1)
	check("then they are let go and off", got("flee", p) == 1 and not g.blocked[p.h] and last("keep", p) == false)
	g.aimed = p forget() run(19) check("and not asked again at once", got("hands", p) == 0)
	p = gives_up() p.health = 150 run(0.1) check("hurt: let go", got("flee", p) == 1 and not g.blocked[p.h])
	p = gives_up() p.health = 10 run(0.1) check("shot down: let go, not told to run", got("flee", p) == 0 and not g.blocked[p.h])
	p = gives_up({ busy = true }) run(4) check("hands that never go up: free, and not chased away", got("flee", p) == 0 and not g.blocked[p.h])
	p = gives_up() p.pop = 7 g.aimed = nil forget() run(3) check("taken over by a story: not disturbed", to(p) == 0)
	p = gives_up() g.cutscene = true run(3) check("a cutscene: let go, not told to run", not g.blocked[p.h] and got("flee", p) == 0)
	p = gives_up() cfg.on = false run(3) check("turned off: let go", not g.blocked[p.h])
	p = gives_up() unload("reload") check("a reload lets go at once", not g.blocked[p.h]) run(0.1)
	for what, over in { ["a cop"] = { cop = true }, ["armed"] = { hand = 1 }, ["a fighter"] = { fights = true }, ["far away"] = { y = 20 }, ["a story's"] = { pop = 7 }, ["giving up already"] = { giving_up = true }, ["on the ground"] = { down = true } } do
		check("no hands up: " .. what, got("hands", gives_up(over)) == 0)
	end
	check("the setting off", got("hands", gives_up(nil, { give = 1 })) == 0)
	fresh({ give = 3 })
	for i = 1, 20 do g.people[i] = person(7400 + i, { y = 20 }) g.aimed = g.people[i] frame(FRAME) end
	run(1) for i = 1, 20 do g.people[i].y = 3 g.aimed = g.people[i] frame(FRAME) end
	check("someone who was too far away may give up a moment later", got("hands") > 5)
	fresh({ give = 2 })
	for i = 1, 300 do g.aimed = walker(6000 + i) frame(FRAME) end
	check("some give up", got("hands") > 80 and got("hands") < 160)
	fresh({ give = 3 }) g.my_gun = false
	for i = 1, 20 do g.aimed = walker(7000 + i) frame(FRAME) end
	check("bare hands frighten nobody", got("hands") == 0)
	g.my_gun = true g.aimed = nil
	for i = 1, 20 do g.locked = walker(7100 + i) frame(FRAME) end
	check("a controller's lock-on counts", got("hands") > 5)
	fresh({ give = 3 }) local b = walker(7300) g.blocked[b.h] = true g.aimed = b run(30)
	check("someone the game has react to nothing stays that way", g.blocked[b.h] and got("hands", b) + got("block", b) == 0)
end

-- ---- those who fight
do
	fresh() local p = walker(8000, { fights = true, hand = 4 }) run(2)
	check("the game's own by default", to(p) == 0)
	cfg.aim = 4 run(3)
	check("deadly, again and again", got("accuracy", p) >= 5 and last("accuracy", p) == 2.5 and last("rate", p) == 200 and got("damage", p) == 0)
	fresh({ aim = 4 }) all[PARTNER] = person(0x11, { h = PARTNER, fights = true }) g.people = { all[PARTNER] } run(2)
	check("the other lead is never changed", got("accuracy") == 0)
	fresh({ aim = 4 }) p = walker(8005, { fights = true }) g.people[2] = p run(0.5)
	check("someone listed twice is told once", got("accuracy", p) == 1)
	fresh({ gun = 4 }) p = walker(8001, { fights = true, hand = 4, damage = 1.5 })
	local knife, shooter = walker(8002, { fights = true, hand = 1 }), person(8003, { fights = true, hand = 4, cop = true })
	car(210, person(8004), shooter) run(3)
	check("brutal: once, on top of their own, with a gun only, police in a car too", got("damage", p) == 1 and p.damage == 3 and to(knife) == 0 and shooter.damage == 2)
	cfg.gun = 1 run(1) check("another setting starts from their own", p.damage == 0.75)
	g.cutscene = true run(1) check("a cutscene has them as they were", p.damage == 1.5 and shooter.damage == 1) g.cutscene = false run(1)
	for i = 1, 400 do g.people = { p, walker(8100 + i, { fights = true, hand = 4 }) } run(0.5) end
	check("whoever outlives hundreds hurts no differently", p.damage == 0.75)
	unload("reload") check("a reload gives all back", p.damage == 1.5 and shooter.damage == 1)
	local changed = 0 for i = 1, 400 do if all[H(8100 + i)].damage ~= 1 then changed += 1 end end
	check("also to the hundreds", changed == 0)
end

-- ---- what can go wrong
for _, l in logs do if l:find("goes on without") then error(l) end end -- a call the stub refused
fresh() forget()
for name in N do -- each native in turn is missing: the mod goes on, and leaves nobody changed
	if name == "PLAYER::PLAYER_PED_ID" then continue end
	fresh({ give = 3, aim = 4, gun = 4, notice = 3 })
	g.lacks[name] = true
	local p, f = walker(9000), walker(9001, { fights = true, hand = 4 })
	car(220, person(9002)) g.aimed = p
	run(3) g.aimed = nil run(3) cfg.on = false run(2)
	local way_back = name:find("SET_BLOCKING") or name:find("SET_PED_TO_PLAYER") or name:find("GET_ENTITY_POPULATION")
	check("without " .. name, way_back or (not g.blocked[p.h] and f.damage == 1))
end
for _, l in logs do if l:find("left alone") then error(l) end end
fresh() walker(curious(2, 0))
for i = 1, 5 do local p = walker(9100 + i) g.aimed = p end
g.calls = 0 frame(FRAME) local quiet = g.calls
check("a frame between two looks around costs a handful of calls", quiet < 30)
local lines = 0 for _, l in logs do if l:find(" min: ") then lines += 1 end end
check("the log has a line now and then", lines > 3 and lines < 30)
do
	local p = gives_up()
	local read = vise.memory.read
	vise.memory.read = function() error("unreadable") end run(1) vise.memory.read = read
	check("an error lets the held go, says so and ends what is done to people", not g.blocked[p.h] and logs[#logs]:find("left alone until the next start") ~= nil)
	forget() g.aimed = p walker(curious(2, 0)) run(25)
	check("the streets go on", got(PEOPLE) > 0 and got("hands") + got("look") == 0)
end
print("lively npcs: " .. n .. " checks passed")
