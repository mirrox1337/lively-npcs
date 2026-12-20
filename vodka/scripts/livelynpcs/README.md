# Lively NPCs (Lua, for Vodka)

Busier streets that follow the clock, the rain and your wanted level, drivers with a character of their own, and
people who notice you. A Lua mod for ViceMenu; the same files work on Windows and Linux.

Needs `ViceHook.dll` and `ViceMenu.asi`, 0.12.0 or newer: https://github.com/0x000NULL/vicehook/releases

## Install

1. Close the game.
2. Unzip into the `mods` folder that holds `ViceMenu.asi`, so that you get `mods/scripts/livelynpcs/main.lua`.
   For Vodka that is the `mods` folder beside `vodka.exe`.
3. Start the game.

## Settings

ViceMenu > Lua mods > Lively NPCs. Each can be left at the game's own.

- **People on the streets, Traffic, Parked vehicles**: 50 % to 200 %.
- **Follow the time of day**: half as busy from 01 to 04, busier at rush hour; drivers pushier from 23 to 04.
- **Follow the weather**: rain empties the pavements (down to four in ten), thins traffic and calms drivers.
- **Follow your wanted level**: each star takes 15 % of the people and 8 % of the traffic off the streets.
- **Drivers**: each driver near you gets a character of their own: calm, mixed (a few hotheads) or aggressive.
- **People notice you**: people on foot within 7 m may glance at you; more of them when you are wanted.
- **At gunpoint**: unarmed people you aim a gun at may put their hands up instead of running.
- **People who fight you**: how well and how fast those who shoot at you fire.
- **NPC gun damage, NPC punches, Police patrols**.

Only ambient people are touched: never the player, the other lead, story or mission characters, the dead, or
animals. Nothing is done per person during a cutscene.

## State

The rules are the same as in the PengVIn version. This Lua version passes its test against a stub game, with every
native's arguments checked against ViceHook 0.13's own table, but it has **not yet been tried in the game**. If the
scan of people nearby meets an error it stops for the session and says so in `ViceHook.log`; the street densities
go on. Lua has no fault guard of its own: a fault inside one of the game's natives is ViceHook's to catch.
Test: `lua tests/test.lua` from the `vodka` folder of the repository.

To remove it, delete the `livelynpcs` folder. MIT licence.
