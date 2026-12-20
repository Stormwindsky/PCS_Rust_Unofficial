# Pinball Construction Rust Edition Unofficial

An unofficial Rust port of **Pinball Construction Set**, created by **Bill Budge in 1982**
for the Apple II (released as open source under the MIT license), ported to Rust in
**2026 by Stormwindsky**.

## Languages

Default: **English (US)**. Also available in **English (UK)**, **Français (France)** and
**Français (Québec)**. Change it in the workshop under the *Settings* tool (screwdriver icon,
"Language" selector at the bottom of the panel). The choice is remembered between sessions.

## How it was ported

The port is based on the original 6502 source code (physics, parts library, scoring,
wiring and sound tables). Faithful details kept from the original:

* 280x192 Apple II hi-res look and palette, 5x5 pixel ball, pixel-exact collisions
* Integer ball physics with 1/32-pixel accumulators; gravity every (mask+1) ticks, terminal speed -47
* Surface bounces with a 5.625 degree quantised angle and the original elasticity table
* Bumper kick, slingshot kick faces, one-way gates, knockers, drop targets, spinner, magnet, traps
* Flipper kick curve (FLPVCTR) depending on where the ball hits the flipper
* The original parts bin layout, time masks, score table and bonus table
* AND-gate wiring (three parts -> bonus / bonus multiplier / sound)
* Speaker effects rebuilt from the original EFFECTS/NOTES tables

The original bitmaps are not in the open-source release, so artwork is redrawn procedurally.
This is a re-implementation in Rust, not a line-by-line transliteration of the assembly.

## Controls

| Action | Keys |
|---|---|
| Left flipper | Z / Left / Left Shift / A |
| Right flipper | / or Right / Right Shift / L / . |
| Plunger | hold Space or Down, release to launch |
| Back to workshop | Esc |
| Mute | F2 |

Workshop (editor): drag parts from the bin onto the table; drag a part back to the bin (or press Del)
to remove it; drag wall corners to reshape (Shift+click an edge adds a corner, right click removes one,
C = colour, B = solid/background). Tool column: Hand, Pliers, Settings, Score & Sound,
Wiring, Disk, Play. Press **P** to play, **S** save, **L** load, **N** new, **F1** help.

Tables are saved as `.pct` text files in `~/.local/share/PinballConstructionRustEdition`
(Linux) or `%APPDATA%\PinballConstructionRustEdition` (Windows); override with `PCS_TABLES`.

## Build

    cargo build --release
    cargo build --release --target x86_64-pc-windows-gnu   # needs mingw-w64

Linux needs `libasound2` at runtime (bundled in the AppImage as a fallback).

## Licenses (two independent licenses)

| Component | License |
|---|---|
| Source code (`src/`, `build.rs`, `Cargo.toml`, documentation) | **MIT** - see `LICENSE` |
| Application icon (`assets/icon/`, distributed separately) | **CC0 1.0 Universal** - see `assets/icon/LICENSE` |

The two licenses are independent. The MIT license covers the source code only and does not
apply to the icon; the CC0 dedication covers the icon only and does not apply to the source
code. The source code does not depend on the icon: if `assets/icon/` is absent, the program
still builds and runs (only the Windows executable icon is omitted). Binary releases
(`.exe`, `.AppImage`) bundle the CC0 icon alongside the MIT-licensed program; each part
keeps its own license.
