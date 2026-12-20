-- Lively NPCs for ViceMenu (ViceHook 0.12.0 or newer): busier streets that follow the clock, the rain and your wanted
-- level, drivers with a character of their own, and people who notice you. The Lua twin of the PengVIn mod of the
-- same name; the rules are the same.
-- Twice a second the people near the player are gone through. Only ambient people: never the player, the other lead,
-- story or mission characters, the dead, or animals. Nothing is done per person during a cutscene.
-- shortcut: Lua has no fault guard of its own, so a native that faults is ViceHook's to catch; move the scan to a
-- guarded plugin if that ever shows.
local LEVELS = {"50 %", "75 %", "Game's own", "125 %", "150 %", "200 %"}
local LEVEL = {0.5, 0.75, 1.0, 1.25, 1.5, 2.0}
local HITS = {"Half", "Game's own", "Harder (x1.5)", "Brutal (x2)"}
local HIT = {0.5, 1.0, 1.5, 2.0}
local TEMPERS = {"Game's own", "Calm", "Mixed: mostly calm, a few hotheads", "Aggressive"}
local NOTICES = {"Off", "Some people", "Most people"}
local AIMS = {"Game's own", "Poor shots", "Good shots", "Deadly"}
local YIELDS = {"Game's own", "Some give up", "Most give up"}
local NOTICE_M = 7.0     -- people this close (metres) may glance at you
local SCAN_EVERY = 500   -- milliseconds
local MOST = 24          -- people looked at per scan

local cfg = vh.settings({
  {key = "on", label = "Lively NPCs", default = true},
  {key = "people", label = "People on the streets", default = LEVELS[5], options = LEVELS},
  {key = "traffic", label = "Traffic", default = LEVELS[4], options = LEVELS},
  {key = "parked", label = "Parked vehicles", default = LEVELS[3], options = LEVELS},
  {key = "clock", label = "Follow the time of day", default = true},
  {key = "rain", label = "Follow the weather", default = true},
  {key = "heat", label = "Follow your wanted level", default = true},
  {key = "temper", label = "Drivers", default = TEMPERS[3], options = TEMPERS},
  {key = "notice", label = "People notice you", default = NOTICES[2], options = NOTICES},
  {key = "give", label = "At gunpoint", default = YIELDS[2], options = YIELDS},
  {key = "aim", label = "People who fight you", default = AIMS[1], options = AIMS},
  {key = "gun", label = "NPC gun damage", default = HITS[2], options = HITS},
  {key = "melee", label = "NPC punches", default = HITS[2], options = HITS},
  {key = "cops", label = "Police patrols", default = true},
})

local function index(list, value) for i, v in ipairs(list) do if v == value then return i end end return 1 end
local function clamp(v, lo, hi) return math.max(lo, math.min(hi, v)) end

-- How busy the hour is: quiet in the dead of night, thinner late and early, rush hours morning and afternoon.
local function by_clock(hour)
  hour = hour % 24
  if hour >= 1 and hour <= 4 then return 0.5 end
  if hour == 0 or hour == 5 or hour == 23 then return 0.75 end
  if (hour >= 7 and hour <= 9) or (hour >= 16 and hour <= 18) then return 1.25 end
  return 1.0
end
-- How rain (the game's rain level, 0 to 1) empties the streets: `keeps` is the share still out in a downpour.
local function by_rain(rain, keeps)
  if type(rain) ~= "number" or rain ~= rain then rain = 0 end
  return 1 - (1 - keeps) * clamp(rain, 0, 1)
end
-- How a wanted level (0 to 5 stars) empties the streets: `per_star` is the share lost with each star.
local function by_wanted(stars, per_star) return 1 - per_star * clamp(stars, 0, 5) end
-- The multiplier to send this frame, or nil when it comes to the game's own, so nothing of the game's is touched.
local function density(level, hour, share)
  local m = LEVEL[level] * (hour and by_clock(hour) or 1) * share
  if math.abs(m - 1) > 0.001 then return m end
end
-- The mood on the roads: pushier late at night (23 to 04, a third more), down to half as pushy in a downpour.
local function mood(hour, rain)
  local night = hour and (hour % 24 == 23 or hour % 24 <= 4) and 1.33 or 1.0
  return night * by_rain(rain, 0.5)
end
-- A driver's character: ability 0.5 to 1 and aggressiveness 0 to 1, by the temper (2 calm, 3 mixed, 4 aggressive)
-- and the mood. u and v are 0 to 1. Mixed squares the draw, so most are calm and a few are not.
local function driver(temper, m, u, v)
  local aggressive = temper == 2 and 0.3 * v or temper == 4 and 0.5 + 0.5 * v or v * v
  return 0.5 + 0.5 * u, clamp(aggressive * m, 0, 1)
end
-- Whether someone `dist` metres away glances at you; r is 0 to 99. Level 2: three in ten, 3: seven in ten; each
-- wanted star adds fifteen, up to 95. Off stays off.
local function notices(level, stars, dist, r)
  local chance = ({0, 30, 70})[level] or 0
  if chance > 0 then chance = math.min(95, chance + 15 * clamp(stars, 0, 5)) end
  return dist <= NOTICE_M and r < chance
end
-- How long a glance lasts, in milliseconds: one to two seconds from afar, up to about five from right beside you.
local function glance_ms(dist, r) return 1000 + math.floor((1 - clamp(dist / NOTICE_M, 0, 1)) * 3000) + r % 1000 end
-- How well someone fighting you shoots: accuracy and shoot rate, 0 to 100; nil leaves them as the game made them.
local function aim(level, r)
  local a = ({nil, {8, 35}, {45, 75}, {75, 95}})[level]
  if a then return a[1] + r % 11, a[2] + (r >> 8) % 6 end
end
-- Whether someone at gunpoint gives up; r is 0 to 99. Level 2: four in ten, 3: eight in ten.
local function yields(level, r) return r < (({0, 40, 80})[level] or 0) end
-- For a value the game keeps once set: what to send now, if anything. Nothing while the game's own (1) was never
-- changed; once changed, going back to 1 is sent too. `sent` is a one-slot table.
local function change(sent, want)
  if sent[1] == want or (sent[1] == nil and want == 1) then return nil end
  sent[1] = want
  return want
end
-- The pairs of cells in the game's array of nearby people: `count` and the bytes from +0x28, at most `max` pairs,
-- without empty or repeated ones. Nothing when the count cannot be believed.
local function handles(count, bytes, max)
  local out, seen = {}, {}
  if type(count) ~= "number" or count < 0 or count > 256 then return out end
  for i = 0, math.min(count, max) - 1 do
    if #bytes < i * 16 + 16 then break end
    local a, b = string.unpack("<i8i8", bytes, i * 16 + 1)
    local key = a .. ":" .. b
    if (a ~= 0 or b ~= 0) and not seen[key] then seen[key] = true out[#out + 1] = {a, b, key} end
  end
  return out
end
-- The two cells of an entity, from its text ("entity <pointer>:<pointer>"): ViceHook gives no other way to them.
local function cells(entity)
  local a, b = tostring(entity):match("^entity (%S+):(%S+)$")
  local function num(t) if not t then return nil end if t:find("nil") or t:find("null") then return 0 end return tonumber((t:gsub("^0[xX]", "")), 16) end
  a, b = num(a), num(b)
  if a and b then return a, b end
end

local said = {}
-- A native by name; on an error, says so once and gives `default`.
local function native(default, name, ...)
  local ok, value = pcall(vh.native, name, ...)
  if ok then return value end
  if not said[name] then said[name] = true vh.log("goes on without " .. name .. ": " .. tostring(value)) end
  return default
end

local gun, melee, cops = {}, {}, {}
local seen = {drivers = {}, glanced = {}, fighters = {}, yielded = {}}
local counts = {drivers = 0, glances = 0, fighters = 0, yielded = 0}
local scan_at, said_at, broken, road_mood, stars = 0, 0, false, 1.0, 0

-- True the first time for `who`, and again once `after` milliseconds have passed.
local function due(book, who, now, after)
  if book[who] and now - book[who] < after then return false end
  book[who] = now
  return true
end

-- Goes through the people near the player once. Any error ends the scans for this session.
local function scan(now)
  local temper, notice, aim_level, give = index(TEMPERS, cfg.temper), index(NOTICES, cfg.notice), index(AIMS, cfg.aim), index(YIELDS, cfg.give)
  local me = vh.native("PLAYER::PLAYER_PED_ID")
  if not me or vh.native("AUDIO::_0x5729033625EDA6F2") then return end  -- a cutscene directs its own people
  local here = vh.native("ENTITY::GET_ENTITY_COORDS", me, false)
  -- who the player aims a gun at, if anyone: the pair of natives ViceMenu itself uses
  local aimed
  if give > 1 then
    local t = vh.buffer(16)
    if vh.native("PLAYER::GET_ENTITY_PLAYER_IS_FREE_AIMING_AT", vh.native("PLAYER::GET_PLAYER_INDEX"), t) then aimed = t:entity(0) end
  end
  local partner = vh.native("PLAYER::VI_GET_SECONDARY_PLAYER_PED")
  -- the game leaves a pointer to its own array in the buffer: a count at +0x10, two cells per person from +0x28
  local out = vh.buffer(64)
  vh.native("PED::GET_PED_NEARBY_PEDS", me, out, -1)
  local arr = out:i64(0)
  if arr < 0x10000 then return end
  local count = string.unpack("<I8", vh.mem_read(arr + 0x10, 8))
  if count < 1 or count > 256 then return end
  local one = vh.buffer(16)
  for _, h in ipairs(handles(count, vh.mem_read(arr + 0x28, math.min(count, MOST) * 16), MOST)) do
    one:set_i64(0, h[1]) one:set_i64(8, h[2])
    local e, who = one:entity(0), h[3]
    local ambient = e ~= me and e ~= partner and vh.native("ENTITY::DOES_ENTITY_EXIST", e) and vh.native("ENTITY::IS_ENTITY_A_PED", e)
      and not vh.native("PED::IS_PED_A_PLAYER", e) and not vh.native("ENTITY::IS_ENTITY_DEAD", e) and vh.native("PED::IS_PED_HUMAN", e)
      and not vh.native("ENTITY::IS_ENTITY_A_MISSION_ENTITY", e)
    if ambient then
      local pop = vh.native("ENTITY::GET_ENTITY_POPULATION_TYPE", e)
      ambient = pop >= 1 and pop <= 5
    end
    if ambient then
      -- whoever fights the player, on foot or from a vehicle: an aim once per fighter
      local fights = vh.native("PED::IS_PED_IN_COMBAT", e, me)
      if fights and aim_level > 1 and due(seen.fighters, who, now, 600000) then
        local accuracy, rate = aim(aim_level, math.random(0, 0xFFFF))
        vh.native("PED::SET_PED_ACCURACY", e, accuracy)
        vh.native("PED::SET_PED_SHOOT_RATE", e, rate)
        counts.fighters = counts.fighters + 1
      end
      if vh.native("PED::IS_PED_IN_ANY_VEHICLE", e, false, false, false) then
        -- a character once per driver (again after ten minutes: the game reuses handles)
        if temper > 1 and due(seen.drivers, who, now, 600000) then
          local ability, aggressive = driver(temper, road_mood, math.random(), math.random())
          vh.native("PED::SET_DRIVER_ABILITY", e, ability)
          vh.native("PED::SET_DRIVER_AGGRESSIVENESS", e, aggressive)
          counts.drivers = counts.drivers + 1
        end
      elseif fights then
        -- left to the fight
      elseif aimed and aimed == e then
        -- one draw per person and 20 seconds; the armed (police among them) and the rest do as the game has them
        if due(seen.yielded, who, now, 20000) and not vh.native("WEAPON::IS_PED_ARMED", e, 7) and yields(give, math.random(0, 99)) then
          vh.native("TASK::TASK_HANDS_UP", e, 6000, me, -1, 0)
          counts.yielded = counts.yielded + 1
        end
      elseif notice > 1 and due(seen.glanced, who, now, 25000) then
        local at = vh.native("ENTITY::GET_ENTITY_COORDS", e, false)
        local dist = math.sqrt((at.x - here.x) ^ 2 + (at.y - here.y) ^ 2 + (at.z - here.z) ^ 2)
        local a, b = cells(me)
        if a and notices(notice, stars, dist, math.random(0, 99)) then
          -- the game's "look at entity" (unnamed in this table): person, whom (two cells), milliseconds, flags, priority, 0
          vh.native("TASK::_0x794E332BFAC1C285", e, a, b, glance_ms(dist, math.random(0, 999)), false, 2, 0)
          counts.glances = counts.glances + 1
        end
      end
    end
  end
  -- forget the people long gone
  for _, book in pairs(seen) do
    local size = 0 for _ in pairs(book) do size = size + 1 end
    if size > 512 then for who, at in pairs(book) do if now - at > 120000 then book[who] = nil end end end
  end
  local all = counts.drivers + counts.glances + counts.fighters + counts.yielded
  if all // 50 > said_at then
    said_at = all // 50
    vh.log(string.format("so far: %d drivers given a character, %d glances, %d fighters given an aim, %d gave up at gunpoint", counts.drivers, counts.glances, counts.fighters, counts.yielded))
  end
end

vh.on_frame(function()
  local on = cfg.on
  -- densities hold for one frame only, so they are sent every frame, and nothing needs undoing
  if on then
    local hour = cfg.clock and native(12, "CLOCK::GET_CLOCK_HOURS") or nil
    local rain = cfg.rain and native(0, "MISC::GET_RAIN_LEVEL") or 0
    stars = 0
    if cfg.heat then
      local me = native(nil, "PLAYER::PLAYER_PED_ID")
      stars = me and native(0, "PLAYER::GET_PLAYER_WANTED_LEVEL", me) or 0
    end
    road_mood = mood(hour, rain)
    -- what stays out in a downpour, and what each star takes away: people, traffic, parked
    local function send(setting, keeps, per_star, names)
      local m = density(index(LEVELS, setting), hour, by_rain(rain, keeps) * by_wanted(stars, per_star))
      if m then for _, name in ipairs(names) do native(nil, name, m) end end
    end
    send(cfg.people, 0.4, 0.15, {"PED::SET_PED_DENSITY_MULTIPLIER_THIS_FRAME", "PED::SET_SCENARIO_PED_DENSITY_MULTIPLIER_THIS_FRAME", "PED::_SET_AMBIENT_PED_DENSITY_MULTIPLIER_THIS_FRAME"})
    send(cfg.traffic, 0.85, 0.08, {"VEHICLE::SET_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME", "VEHICLE::SET_RANDOM_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME"})
    send(cfg.parked, 1.0, 0.0, {"VEHICLE::SET_PARKED_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME"})
  end
  -- these the game keeps: sent when they change, and put back when the mod or the setting is turned off
  local v = change(gun, on and HIT[index(HITS, cfg.gun)] or 1)
  if v then native(nil, "PLAYER::_0x78EDA3613BACC1C1", v + 0.0) end  -- the game's "AI weapon damage" modifier
  v = change(melee, on and HIT[index(HITS, cfg.melee)] or 1)
  if v then native(nil, "PED::SET_AI_MELEE_WEAPON_DAMAGE_MODIFIER", v + 0.0) end
  v = change(cops, (on and not cfg.cops) and 0 or 1)
  if v then native(nil, "PED::SET_CREATE_RANDOM_COPS", v > 0.5) end

  local now = vh.ticks()
  local wanted = cfg.temper ~= TEMPERS[1] or cfg.notice ~= NOTICES[1] or cfg.aim ~= AIMS[1] or cfg.give ~= YIELDS[1]
  if on and not broken and wanted and now >= scan_at then
    scan_at = now + SCAN_EVERY
    local ok, why = pcall(scan, now)
    if not ok then
      broken = true
      vh.log("the scan of people nearby stopped (" .. tostring(why) .. "); everything done per person is off until the next start")
    end
  end
end)

-- for the tests
if LIVELY_NPCS_TEST then
  LIVELY_NPCS_TEST.logic = {by_clock = by_clock, by_rain = by_rain, by_wanted = by_wanted, density = density, mood = mood, driver = driver,
    notices = notices, glance_ms = glance_ms, aim = aim, yields = yields, change = change, handles = handles, cells = cells}
end
