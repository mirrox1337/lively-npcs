# Lively NPCs for PengVIn

A native [PengVIn](https://radicle.network/nodes/iris.radicle.network/rad:z2K8fticzSEZb5PF9YDFk2GHY3V3b) mod for
GTA VI (title 1.0.2.1) that makes the streets busier and the people on them less alike.

## What it does

Every setting is under Pause → Settings → PengVIn → Mods, and each can be left at the game's own.

| Setting | What it does | Default |
|---|---|---|
| People on the streets | How many people walk and stand around, 50 % to 200 % | 150 % |
| Traffic | How many vehicles drive around, 50 % to 200 % | 125 % |
| Parked vehicles | How many vehicles stand parked, 50 % to 200 % | Game's own |
| Follow the time of day | Half as busy from 01 to 04, thinner late and early, busier at rush hour, changing minute by minute; drivers are pushier from 23 to 04 | On |
| Follow the weather | Rain empties the pavements (down to four in ten), thins traffic a little and calms drivers | On |
| Follow your wanted level | Each star takes 15 % of the people and 8 % of the traffic off the streets | On |
| When the game gets slow | About a tenth below this frame rate the extra people and vehicles fade away, and come back once it runs well again | Below 30 fps |
| Drivers | Each driver near you gets a character of their own: calm, mixed (a few hotheads) or aggressive. Police keep the game's own | Mixed |
| People notice you | People on foot within 7 m who can see you may look at you for a moment, less and less often if you stay; more of them do when you are wanted | Some people |
| At gunpoint | Unarmed people within 15 m may put their hands up, keep them up while your gun is on them, and get away once you lower it | Some give up |
| People who fight you | How often the shots of police and others hit, and how fast they fire: poor, good or deadly | Game's own |
| NPC gun damage, NPC punches | How much the shots of those who fight you, and everyone's blows, hurt: half to double | Game's own |
| Police patrols | Whether police drive and walk around on their own | On |

Good to know:

- If you choose more people or traffic than the game's own, night and rain never take them below the game's own. Only
  your wanted level does.
- The number of people changes in steps of an eighth, since each new number makes the game draw the size of every group on
  the street again.
- Where the game itself asks for another number of people for a while, as a mission may, it gets that number, or fewer if
  you chose fewer. A limit it sets for vehicles is left alone.
- The same driver always gets the same character. Those who have one keep it until they are gone, also when you change the
  setting to "Game's own". Everything else goes back to the game's own within a couple of seconds.
- Drivers and those who fight you are reached within about 60 m.
- "NPC gun damage" is given to someone who fights you with a gun in the hand, and then counts for their blows too, on top of
  "NPC punches". "NPC punches" counts for everyone, story characters included.
- Another mod that sets the number of people or vehicles competes with this one.
- Apart from punches, only ordinary people are touched: never the player, the other lead, story or mission characters, the
  dead, or animals.
- During a cutscene the streets and the people are the game's own, and whoever has their hands up is let go. Only changed
  punches and police patrols stay. Nothing at all is done in the pause menu.

## New in 1.6.0

- **Glances work.** Versions 1.1.0 to 1.5.0 asked for them in a way the game ignored, so nobody ever looked. People now
  look only if they face you and no wall is in between, and one at a time.
- **All people nearby count.** The older versions went through 16 people at most, and through hardly any drivers.
- **50 % means 50 %.** Below 100 % the number of people walking about used to be multiplied twice: 50 % gave a quarter.
- **Fuller nights and rain.** Above 100 %, night and rain no longer take people and traffic below the game's own, and parked
  vehicles no longer follow the hour.
- **Traffic above 100 % works.** The game cut it back to its own before.
- **NPC gun damage works.** The older versions changed a number that has nothing to do with shots: "Half" thinned the
  streets, "Harder" and "Brutal" did nothing.
- **"People who fight you" lasts,** for police too: the game sets their aim anew twice a second. "Good" and "Deadly" also shoot
  faster than usual now, not slower.
- **Drivers keep their character** instead of getting a new one every ten minutes.
- **Hands stay up** for as long as you aim, a controller's lock-on counts as aiming, and everyone is let go again.
- The extra people and vehicles ease off while the game runs slowly, and nothing goes on in the pause menu.
- The log gets a line after a minute and then every ten, with the average number of people nearby and how
  many frames went by without the mod.

## State

A build of 1.6.0 ran in the game for an hour and a half: the game confirmed 56 of 62 glances. The corrections made after
that (how many people, how those who fight you shoot, drivers, limits set by the game) pass their tests, which run the whole
mod on a made-up street, but have **not yet been tried in the game**. Nobody gave up at gunpoint in that run and the settings
for fights stood at the game's own, so hands up and changed fights have not been seen at work. How the calls take their
arguments was read in the game's own code.

If one of the game's functions faults, PengVIn catches it and the mod carries on without the answer. After three faults
PengVIn refuses that function for the rest of the session, and says so in its own run log. If the mod itself fails while it
goes through the people, it lets go of whoever is held, leaves people alone until the next start and writes that to its log.
That log also says how many glances and raised hands the game confirmed.

## Build and install

With the source of PengVIn 0.3.2 or later in a folder named `PengVIn` beside this repository (or its path set in
`Cargo.toml`):

```bash
cargo test
cargo build --release
```

Close the game, put `mod.toml` and `target/release/liblively_npcs.so` in `~/.local/share/PengVIn/mods/lively-npcs/` and
start it again. The log is `~/.local/share/PengVIn/mods/.pengvin/logs/lively-npcs.log`.

## VISE (Luau) version, for Windows and Vodka

The same mod as one Luau script for [VISE](https://github.com/letilav0/VISE): `vise/scripts/lively_npcs.luau`. Same rules,
same defaults; it needs no ViceHook. The same file works on Windows and on Linux. It needs VISE 0.4.0 or later with its
`scripts/lib/menu_bridge.luau`.

1. Copy `lively_npcs.luau` into VISE's `scripts` folder beside the game (for Vodka: beside `vodka.exe`), so that you get
   `scripts/lively_npcs.luau`. VISE picks it up without a restart.
2. In the game: VISE menu (F4) → Extensions & Custom Menus → Lively NPCs. A setting with options steps to the next one each
   time you press it; the others are switches.

Run only one version of Lively NPCs at a time. To remove it, delete the file.

What differs from the PengVIn version: VISE does not tell a script where the game lies in memory, so this one cannot see that
the game itself asked for another number of people, as a mission may. Outside cutscenes your setting counts then. Room for
more vehicles is asked for once, so a limit the game sets later stands, until a cutscene ends or you change the settings.

State: **not yet tried in the game.** It passes its test on a made-up street with VISE's own `menu_bridge.luau`, VISE's
static checker finds nothing wrong, and VISE 1.1.0's offline test host (`vise-mod-test`) loads and runs it. Tests, from the
`vise` folder:

```bash
sh tests/run.sh <VISE>/scripts/lib
```

`tests/host.test.luau` is for `vise-manage test`: put it in a `tests` folder beside a copy of the script.

## Credits and licence

Facts only, no code: native ids come from PengVIn's native catalogue and ViceHook's native table for this title. Villain
Wear documents the list of nearby people (after Kerosene). FruitBridge describes the target of a look the same way. Kerosene
and Leonida Patrol showed what it takes to keep hands up, and Kerosene that the police setting has to be repeated. The
Contractor and VISE showed that traffic has a cap, VI Emotes how to tell that the game is paused, and Florinida FR how such
mods fare in the game.

The source is MIT, and so is PengVIn's `pengvin-mod` crate, which the built library contains, since PengVIn 0.3.2: pass its
licence on together with a binary. A library built with an older PengVIn is under that crate's GPL-3.0-or-later instead.

Not affiliated with Rockstar Games or Take-Two Interactive.
