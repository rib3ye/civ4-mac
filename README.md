# Civilization IV for Apple silicon

Turns the Windows version of *Civilization IV: Beyond the Sword* you bought on [GOG](https://www.gog.com/game/sid_meiers_civilization_iv_the_complete_edition) into a native Mac app. No Wine, no emulator: the Windows program is translated to Rust and compiled on your Mac.

**No game files are included.** You need your own copy of the Complete Edition.

## Build it

1. Download the offline Windows installer from GOG (one `.exe`, one `.bin`).
2. In Terminal:
   ```bash
   git clone https://github.com/rib3ye/civ4-mac.git && cd civ4-mac && open gog
   ```
3. Drop both files into the `gog` folder that opens, then run:
   ```bash
   ./build.sh
   ```

You get `Civilization IV.app`. Needs an M1 or newer, [Homebrew](https://brew.sh) and 15 GB of free space. Building takes 20 to 40 minutes.

## What's new compared to the Windows game

- **Move all:** one button sends every unit of a type to one place.
- **Upgrade all:** one button upgrades every unit of a type and shows the price first.
- **The original Civ IV soundtrack** is back: Baba Yetu in the menu, the original's Classical age music, shorter silences between songs.
- **Sharp on Retina screens:** text, map, map icons and globe view. Command+P switches it off and on.
- **Faster:** other civs' turns no longer freeze the screen, and the city screen opens quicker.

## Good to know

- Made for Beyond the Sword 3.19 from GOG installer 2.0.0.4. Other versions stop with a message.
- Bundled mods and LAN games work. Internet games (GameSpy is gone) and voice chat don't.
- Saves are in `~/Library/Application Support/Civ4Mac`.

[MIT license](LICENSE) for the code in this repo. It does not cover the game or the app you build from it, so please don't share that app. Not affiliated with Firaxis, 2K or GOG.
