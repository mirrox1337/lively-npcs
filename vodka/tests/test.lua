-- Lively NPCs against a stub game: cd vodka && lua tests/test.lua
-- The stub checks every native's arguments against ViceHook 0.13's own table (read out of ViceMenu.asi).
local frame, cfg, logs, now = nil, nil, {}, 0
LIVELY_NPCS_TEST = {}
local E = {__eq = function(a, b) return a.a == b.a and a.b == b.b end,
  __tostring = function(e) return string.format("entity %016X:%016X", e.a, e.b) end}
local function entity(a, b) return setmetatable({a = a, b = b}, E) end
local function is_e(v) return getmetatable(v) == E end
local B = {}
B.__index = B
function B:i64(o) return self.d[o] or 0 end
function B:set_i64(o, v) self.d[o] = v end
function B:entity(o) return entity(self.d[o] or 0, self.d[o + 8] or 0) end

local me, partner = entity(0x1000, 1), entity(0x1100, 1)
local ARR = 0x7F0000100000
-- the people: by default ambient, alive, human, on foot, 3 m away
local people, sent, hour, rain, stars, cutscene, aimed_at = {}, {}, 12, 0, 0, false, nil
local function person(id, over)
  local p = {e = entity(0x2000 + id, 7), pop = 3, dist = 3}
  for k, v in pairs(over or {}) do p[k] = v end
  people[#people + 1] = p
  return p
end
local function find(e) for _, p in ipairs(people) do if p.e == e then return p end end error("an entity the game never gave: " .. tostring(e)) end
local function note(name, ...) sent[#sent + 1] = {name = name, ...} end
local SIG = {  -- name = {arguments' kinds}, as ViceHook 0.13 has them
  ["PLAYER::PLAYER_PED_ID"] = "", ["PLAYER::VI_GET_SECONDARY_PLAYER_PED"] = "", ["AUDIO::_0x5729033625EDA6F2"] = "",
  ["CLOCK::GET_CLOCK_HOURS"] = "", ["MISC::GET_RAIN_LEVEL"] = "", ["PLAYER::GET_PLAYER_INDEX"] = "",
  ["PLAYER::GET_PLAYER_WANTED_LEVEL"] = "E", ["ENTITY::GET_ENTITY_COORDS"] = "Eb", ["PLAYER::GET_ENTITY_PLAYER_IS_FREE_AIMING_AT"] = "ia",
  ["PED::GET_PED_NEARBY_PEDS"] = "Eai", ["ENTITY::DOES_ENTITY_EXIST"] = "E", ["ENTITY::IS_ENTITY_A_PED"] = "E", ["PED::IS_PED_A_PLAYER"] = "E",
  ["ENTITY::IS_ENTITY_DEAD"] = "E", ["PED::IS_PED_HUMAN"] = "E", ["ENTITY::IS_ENTITY_A_MISSION_ENTITY"] = "E",
  ["ENTITY::GET_ENTITY_POPULATION_TYPE"] = "E", ["PED::IS_PED_IN_COMBAT"] = "EE", ["PED::SET_PED_ACCURACY"] = "Ei", ["PED::SET_PED_SHOOT_RATE"] = "Ei",
  ["PED::IS_PED_IN_ANY_VEHICLE"] = "Ebbb", ["PED::SET_DRIVER_ABILITY"] = "Ef", ["PED::SET_DRIVER_AGGRESSIVENESS"] = "Ef",
  ["WEAPON::IS_PED_ARMED"] = "Ei", ["TASK::TASK_HANDS_UP"] = "EiEii", ["TASK::_0x794E332BFAC1C285"] = "Eaaibia",
  ["PED::SET_PED_DENSITY_MULTIPLIER_THIS_FRAME"] = "f", ["PED::SET_SCENARIO_PED_DENSITY_MULTIPLIER_THIS_FRAME"] = "f",
  ["PED::_SET_AMBIENT_PED_DENSITY_MULTIPLIER_THIS_FRAME"] = "f", ["VEHICLE::SET_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME"] = "f",
  ["VEHICLE::SET_RANDOM_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME"] = "f", ["VEHICLE::SET_PARKED_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME"] = "f",
  ["PLAYER::_0x78EDA3613BACC1C1"] = "f", ["PED::SET_AI_MELEE_WEAPON_DAMAGE_MODIFIER"] = "f", ["PED::SET_CREATE_RANDOM_COPS"] = "b",
}
vh = {log = function(t) logs[#logs + 1] = t end, notify = function() end, ticks = function() return now end,
  on_frame = function(f) frame = f end,
  settings = function(list) cfg = {} for _, o in ipairs(list) do cfg[o.key] = o.default end return cfg end,
  buffer = function(size) assert(size >= 16) return setmetatable({d = {}}, B) end,
  mem_read = function(at, bytes)
    if at == ARR + 0x10 then assert(bytes == 8) return string.pack("<I8", #people) end
    assert(at == ARR + 0x28 and bytes == math.min(#people, 24) * 16, "the array is read where the game keeps it")
    local t = {}
    for i = 1, bytes // 16 do t[i] = string.pack("<i8i8", people[i].e.a, people[i].e.b) end
    return table.concat(t)
  end,
  native = function(name, ...)
    local a, sig = {...}, SIG[name]
    assert(sig, "no " .. name)
    assert(#a == #sig, name .. " takes " .. #sig .. " arguments, not " .. #a)
    for i = 1, #sig do
      local k, v = sig:sub(i, i), a[i]
      local ok = (k == "E" and is_e(v)) or (k == "b" and type(v) == "boolean") or (k == "i" and math.type(v) == "integer")
        or (k == "f" and type(v) == "number") or (k == "a" and (math.type(v) == "integer" or getmetatable(v) == B))
      assert(ok, name .. ": argument " .. i .. " is a " .. type(v) .. ", wanted " .. k)
    end
    if name == "PLAYER::PLAYER_PED_ID" then return me end
    if name == "PLAYER::VI_GET_SECONDARY_PLAYER_PED" then return partner end
    if name == "AUDIO::_0x5729033625EDA6F2" then return cutscene end
    if name == "CLOCK::GET_CLOCK_HOURS" then return hour end
    if name == "MISC::GET_RAIN_LEVEL" then return rain end
    if name == "PLAYER::GET_PLAYER_INDEX" then return 0 end
    if name == "PLAYER::GET_PLAYER_WANTED_LEVEL" then assert(a[1] == me) return stars end
    if name == "PLAYER::GET_ENTITY_PLAYER_IS_FREE_AIMING_AT" then
      if aimed_at then a[2].d[0], a[2].d[8] = aimed_at.e.a, aimed_at.e.b end
      return aimed_at ~= nil
    end
    if name == "PED::GET_PED_NEARBY_PEDS" then assert(a[1] == me and a[3] == -1) a[2].d[0] = ARR return end
    if name == "ENTITY::GET_ENTITY_COORDS" then
      if a[1] == me then return {x = 10, y = 20, z = 30} end
      return {x = 10 + find(a[1]).dist, y = 20, z = 30}
    end
    if name:find("DENSITY") or name == "PLAYER::_0x78EDA3613BACC1C1" or name == "PED::SET_AI_MELEE_WEAPON_DAMAGE_MODIFIER" or name == "PED::SET_CREATE_RANDOM_COPS" then
      return note(name, a[1])
    end
    local p = find(a[1])
    if name == "ENTITY::DOES_ENTITY_EXIST" then return not p.gone end
    if name == "ENTITY::IS_ENTITY_A_PED" then return not p.thing end
    if name == "PED::IS_PED_A_PLAYER" then return false end
    if name == "ENTITY::IS_ENTITY_DEAD" then return p.dead == true end
    if name == "PED::IS_PED_HUMAN" then return not p.animal end
    if name == "ENTITY::IS_ENTITY_A_MISSION_ENTITY" then return p.mission == true end
    if name == "ENTITY::GET_ENTITY_POPULATION_TYPE" then return p.pop end
    if name == "PED::IS_PED_IN_COMBAT" then assert(a[2] == me) return p.fights == true end
    if name == "PED::IS_PED_IN_ANY_VEHICLE" then return p.drives == true end
    if name == "WEAPON::IS_PED_ARMED" then assert(a[2] == 7) return p.armed == true end
    if name == "TASK::_0x794E332BFAC1C285" then
      assert(a[2] == me.a and a[3] == me.b, "looks at the player: the player's two cells")
      assert(a[4] >= 1000 and a[4] <= 5000 and a[5] == false and a[6] == 2 and a[7] == 0)
    end
    if name == "TASK::TASK_HANDS_UP" then assert(a[2] == 6000 and a[3] == me and a[4] == -1 and a[5] == 0) end
    note(name, p, a[2])
  end}
math.randomseed(7)
dofile("scripts/livelynpcs/main.lua")
local L = LIVELY_NPCS_TEST.logic
local n = 0
local function check(what, ok) n = n + 1 if not ok then error("FAILED: " .. what, 2) end end
local function near(a, b) return math.abs(a - b) < 1e-4 end
local function got(name, p) local c = 0 for _, s in ipairs(sent) do if s.name == name and (p == nil or s[1] == p) then c = c + 1 end end return c end
local function value(name) for i = #sent, 1, -1 do if sent[i].name == name then return sent[i][1] end end end
local function run(ms) for _ = 1, ms / 20 do now = now + 20 frame() end end
local function fresh() sent = {} end

-- the logic
check("the clock", L.by_clock(3) == 0.5 and L.by_clock(23) == 0.75 and L.by_clock(8) == 1.25 and L.by_clock(12) == 1 and L.by_clock(27) == 0.5)
check("rain", near(L.by_rain(1, 0.4), 0.4) and L.by_rain(0, 0.4) == 1 and L.by_rain(0 / 0, 0.4) == 1 and near(L.by_rain(7, 0.4), 0.4))
check("wanted", L.by_wanted(0, 0.15) == 1 and near(L.by_wanted(3, 0.15), 0.55) and near(L.by_wanted(99, 0.15), 0.25) and L.by_wanted(-4, 0.15) == 1)
check("density: the game's own is not sent", L.density(3, nil, 1) == nil and L.density(3, 12, 1) == nil and L.density(3, 3, 1) == 0.5 and L.density(5, 8, 1) == 1.875)
check("mood", L.mood(12, 0) == 1 and L.mood(2, 0) > 1 and L.mood(nil, 0) == 1 and near(L.mood(12, 1), 0.5))
local calm, mixed, hot, hotheads = 0, 0, 0, 0
for _ = 1, 5000 do
  local u, v = math.random(), math.random()
  local a1, g1 = L.driver(2, 1, u, v) local _, g2 = L.driver(3, 1, u, v) local _, g3 = L.driver(4, 1, u, v)
  assert(a1 >= 0.5 and a1 <= 1 and g1 <= 0.3 and g3 >= 0.5 and g3 <= 1 and select(2, L.driver(4, 1.33, u, v)) <= 1)
  calm, mixed, hot = calm + g1, mixed + g2, hot + g3
  if g2 > 0.8 then hotheads = hotheads + 1 end
end
check("drivers by temper: calm < mixed < aggressive, a few hotheads when mixed", calm < mixed and mixed < hot and hotheads > 0 and hotheads < 1000)
check("notice", not L.notices(1, 5, 1, 0) and L.notices(2, 0, 6.9, 29) and not L.notices(2, 0, 6.9, 30) and not L.notices(3, 0, 7.1, 0)
  and L.notices(2, 2, 1, 59) and not L.notices(2, 2, 1, 60) and L.notices(3, 5, 1, 94) and not L.notices(3, 99, 1, 95))
check("glance length", L.glance_ms(0.5, 0) > L.glance_ms(6.5, 999) and L.glance_ms(0, 999) <= 5000 and math.type(L.glance_ms(3.3, 5)) == "integer")
local a1, r1 = L.aim(2, 0xFFFF) local a3, r3 = L.aim(4, 0)
check("aim", L.aim(1, 5) == nil and a1 < a3 and r1 < r3 and a1 <= 100 and math.type(a1) == "integer" and math.type(r3) == "integer")
check("yield", not L.yields(1, 0) and L.yields(2, 39) and not L.yields(2, 40) and L.yields(3, 79) and not L.yields(3, 80))
local s = {}
check("change", L.change(s, 1) == nil and L.change(s, 2) == 2 and L.change(s, 2) == nil and L.change(s, 1) == 1)
local bytes = string.pack("<i8i8i8i8i8i8", 7, 8, 0, 0, 7, 8)
check("handles: empty and repeated ones dropped, nonsense refused", #L.handles(3, bytes, 24) == 1 and L.handles(3, bytes, 24)[1][1] == 7
  and #L.handles(9999, bytes, 24) == 0 and #L.handles(5, bytes, 24) == 1 and #L.handles(3, bytes, 1) == 1)
local ca, cb = L.cells(entity(0x1F2A3B4C5D6, 0xFFFFFFFF00000001))
check("an entity's cells from its text, Windows and Linux style", ca == 0x1F2A3B4C5D6 and cb == 0xFFFFFFFF00000001 - 0 and L.cells("x") == nil)
check("with 0x and (nil)", select(1, L.cells(setmetatable({}, {__tostring = function() return "entity 0x1f:(nil)" end}))) == 0x1F
  and select(2, L.cells(setmetatable({}, {__tostring = function() return "entity 0x1f:(nil)" end}))) == 0)

-- the game: streets
run(20)
check("people at 150 %, three natives", got("PED::SET_PED_DENSITY_MULTIPLIER_THIS_FRAME") == 1 and value("PED::SET_PED_DENSITY_MULTIPLIER_THIS_FRAME") == 1.5 and got("PED::_SET_AMBIENT_PED_DENSITY_MULTIPLIER_THIS_FRAME") == 1)
check("traffic at 125 %, parked left alone", value("VEHICLE::SET_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME") == 1.25 and got("VEHICLE::SET_PARKED_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME") == 0)
check("damage and police untouched at the game's own", got("PLAYER::_0x78EDA3613BACC1C1") == 0 and got("PED::SET_CREATE_RANDOM_COPS") == 0)
rain = 1 fresh() run(20) check("a downpour empties the pavements", near(value("PED::SET_PED_DENSITY_MULTIPLIER_THIS_FRAME"), 0.6)) rain = 0
stars = 2 fresh() run(20) check("two stars thin them too", near(value("PED::SET_PED_DENSITY_MULTIPLIER_THIS_FRAME"), 1.5 * 0.7)) stars = 0
cfg.gun, cfg.cops = "Brutal (x2)", false fresh() run(40)
check("damage and police sent once", got("PLAYER::_0x78EDA3613BACC1C1") == 1 and value("PLAYER::_0x78EDA3613BACC1C1") == 2.0 and value("PED::SET_CREATE_RANDOM_COPS") == false)
cfg.on = false fresh() run(40)
check("off: put back, and no densities", value("PLAYER::_0x78EDA3613BACC1C1") == 1.0 and value("PED::SET_CREATE_RANDOM_COPS") == true and got("PED::SET_PED_DENSITY_MULTIPLIER_THIS_FRAME") == 0)
cfg.on, cfg.gun, cfg.cops = true, "Game's own", true

-- the game: people nearby
local driver = person(1, {drives = true})
local walker = person(2)
local far = person(3, {dist = 30})
local story = person(4, {mission = true})
local dog = person(5, {animal = true})
local dead = person(6, {dead = true, drives = true})
local scripted = person(7, {pop = 7, drives = true})
people[#people + 1] = {e = me} people[#people + 1] = {e = partner}
cfg.notice = "Most people" stars = 5 fresh() run(5000)
check("the driver gets a character once", got("PED::SET_DRIVER_ABILITY", driver) == 1 and got("PED::SET_DRIVER_AGGRESSIVENESS", driver) == 1)
check("story, scripted, dead, animal, the player and the other lead are left alone",
  got("PED::SET_DRIVER_ABILITY", dead) + got("PED::SET_DRIVER_ABILITY", scripted) + got("TASK::_0x794E332BFAC1C285", story) + got("TASK::_0x794E332BFAC1C285", dog) == 0)
run(60000)
check("someone close glances now and then, never twice within 25 s", got("TASK::_0x794E332BFAC1C285", walker) >= 1 and got("TASK::_0x794E332BFAC1C285", walker) <= 3)
check("someone far away does not", got("TASK::_0x794E332BFAC1C285", far) == 0)
stars = 0
cfg.give = "Most give up" aimed_at = walker fresh() run(120000)
check("at gunpoint some give up, one draw per 20 s", got("TASK::TASK_HANDS_UP", walker) >= 1 and got("TASK::TASK_HANDS_UP", walker) <= 6)
walker.armed = true fresh() run(120000)
check("the armed never do", got("TASK::TASK_HANDS_UP") == 0)
walker.armed, aimed_at = nil, nil
walker.fights, driver.fights = true, true fresh() run(2000)
check("fighters are left as the game made them by default", got("PED::SET_PED_ACCURACY") == 0)
cfg.aim = "Deadly" run(2000)
check("deadly: an aim once per fighter, on foot or in a vehicle", got("PED::SET_PED_ACCURACY", walker) == 1 and got("PED::SET_PED_SHOOT_RATE", walker) == 1 and got("PED::SET_PED_ACCURACY", driver) == 1)
check("and a fighter gets no glance", got("TASK::_0x794E332BFAC1C285", walker) == 0)
walker.fights, driver.fights = nil, nil
cutscene = true people[#people + 1] = {e = entity(0x9999, 1), pop = 3, dist = 1} fresh() run(30000)
check("a cutscene: nobody is touched", got("TASK::_0x794E332BFAC1C285") + got("PED::SET_DRIVER_ABILITY") == 0)
cutscene = false
for _, l in ipairs(logs) do assert(not l:find("goes on without") and not l:find("stopped"), l) end
check("no native failed and the scan never stopped", true)
vh.mem_read = function() error("unreadable") end run(1000)
check("a scan that fails stops for the session and says so", logs[#logs]:find("stopped") ~= nil)
fresh() run(1000)
check("the streets go on", got("PED::SET_PED_DENSITY_MULTIPLIER_THIS_FRAME") > 0 and got("PED::SET_DRIVER_ABILITY") == 0)
print("lively npcs: " .. n .. " checks passed")
