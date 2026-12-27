#!/bin/sh
# Runs tests/test.luau with VISE's menu_bridge and the mod put in place: sh tests/run.sh <VISE scripts/lib folder>
# (from vise/). Needs `luau` (or LUAU=<path>).
set -e
lib=${1:?usage: sh tests/run.sh <VISE scripts/lib folder>}
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
sed -e 's/\r$//' -e 's/^return MenuBridge$/Bridge = MenuBridge/' "$lib/menu_bridge.luau" > "$dir/bridge.luau"
sed -e "/-- menu_bridge goes here$/r $dir/bridge.luau" -e '/-- the script goes here$/r scripts/lively_npcs.luau' \
	tests/test.luau > "$dir/test.luau"
${LUAU:-luau} "$dir/test.luau"
