# Lively NPCs for PengVIn

A native [PengVIn](https://radicle.network/nodes/iris.radicle.network/rad:z2K8fticzSEZb5PF9YDFk2GHY3V3b) mod for
GTA VI (title 1.0.2.1) that makes the streets busier and the people on them less alike.

## What it does

Every setting is under Pause → Settings → PengVIn → Mods, and each can be left at the game's own.

| Setting | What it does | Default |
|---|---|---|
| People on the streets | How many people walk and stand around, 50 % to 200 % | 150 % |
| Traffic | How many vehicles drive around, 50 % to 200 % | 125 % |
| Parked vehicles | How many vehicles stand parked | Game's own |
| Follow the time of day | Half as busy from 01 to 04, thinner late and early, busier at rush hour; drivers are pushier from 23 to 04 | On |
| Follow the weather | Rain empties the pavements (down to four in ten), thins traffic a little and calms drivers | On |
| Follow your wanted level | Each star takes 15 % of the people and 8 % of the traffic off the streets | On |
| Drivers | Each driver near you gets a character of their own: calm, mixed (a few hotheads) or aggressive | Mixed |
| People notice you | People on foot within 7 m may glance at you; more of them when you are wanted | Some people |
| At gunpoint | Unarmed people you aim a gun at may put their hands up instead of running | Some give up |
| People who fight you | How well and how fast those who shoot at you fire: poor, good or deadly | Game's own |
| NPC gun damage, NPC punches | How much NPC shots and blows hurt, half to double | Game's own |
| Police patrols | Whether police drive and walk around on their own | On |

Only ambient people are touched: never the player, the other lead, story or mission characters, the dead, or animals.
Nothing is done during a cutscene.

## State

Densities, driver characters and glances have run in the game (version 1.1.0). Everything added after that
(hands up at gunpoint, the aim of fighters, rain, the wanted level, the road mood) passes its unit tests but has
**not yet been tried in the game**. The scan of people nearby runs inside PengVIn's fault guard: a fault there
turns the per-person features off for that run and is written to the mod's log.

## Build and install

With PengVIn's source in a folder named `PengVIn` beside this repository (or its path set in `Cargo.toml`):

```bash
cargo test
cargo build --release
```

Put `mod.toml` and `target/release/liblively_npcs.so` in `~/.local/share/PengVIn/mods/lively-npcs/` and start the
game. The log is `~/.local/share/PengVIn/mods/.pengvin/logs/lively-npcs.log`.

## Credits and licence

Facts only, no code: native ids and argument layouts come from PengVIn's native catalogue and ViceHook's native
table for this title; the way to read the list of nearby people is the one Villain Wear documents (after Kerosene).

The source here is MIT. The built library links PengVIn's `pengvin-mod` crate, so a binary you pass on is under that
crate's GPL-3.0-or-later.

Not affiliated with Rockstar Games or Take-Two Interactive.
