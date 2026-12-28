# Civilization IV for Apple silicon

Turns the Windows version of *Civilization IV: Beyond the Sword* you bought on [GOG](https://www.gog.com/game/sid_meiers_civilization_iv_the_complete_edition) into a native Mac app. No Wine, no emulator: the Windows program is translated to Rust and compiled on your Mac.

**No game files are included.** You need your own copy of the Complete Edition. The redrawn pictures below are a separate download that only opens with it.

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

You get `Civilization IV.app`. Needs an M1 or newer, [Homebrew](https://brew.sh) and 15 GB of free space. Building takes 20 to 40 minutes, plus a download of 440 MB for the redrawn pictures.

To update later: `git pull`, then `./build.sh` again. Your saves stay.

## What's new compared to the Windows game

![The game on a Retina screen](docs/pictures/map.jpg)

- **Move all:** one button sends every unit of a type to one place.
- **Upgrade all:** one button upgrades every unit of a type and shows the price first.

  ![The Move all and Upgrade all buttons](docs/pictures/buttons.jpg)
- **Redrawn pictures:** buttons, map icons, ground, roads, trees, buildings and units, up to four times as sharp. They were redrawn from the game's art with an AI image tool.

  ![Buttons in the original, and redrawn](docs/pictures/art.jpg)
- **Text size:** Normal, 110, 120 or 130 %, for the whole interface: text, buttons, icons and panels. Press Command and + or −, or go to Options, Graphics.

  ![The same city screen at normal size and at 130 %](docs/pictures/textsize.jpg)
- **Sharp on Retina screens:** text, map, map icons and globe view. Command+P switches it off and on.
- **The original Civ IV soundtrack** is back: Baba Yetu in the menu, the original's Classical age music, shorter silences between songs.
- **Faster:** other civs' turns no longer freeze the screen, and the city screen opens quicker.
- **Plays well with other apps:** macOS Game Mode stays off, so music or a call in another app keeps running smoothly.

## Good to know

- Made for Beyond the Sword 3.19 from GOG installer 2.0.0.4. Other versions stop with a message.
- Bundled mods and LAN games work. Internet games (GameSpy is gone) and voice chat don't.
- Saves are in `~/Library/Application Support/Civ4Mac`.

[MIT license](LICENSE) for the code in this repo. It does not cover the game, the redrawn pictures (they are based on the game's art, which belongs to its owners), the screenshots, or the app you build, so please don't share that app. Not affiliated with Firaxis, 2K or GOG.
