<p align="center"><img src="media/icon.png" width="96" alt="Bar Bin"></p>
<h1 align="center">Bar Bin</h1>
<p align="center">A small Recycle Bin for the <a href="https://github.com/HuhDept/WinRust">WinRust</a> bar and the Windows tray.</p>

<p align="center"><img src="media/screenshot.png" width="540" alt="Bar Bin and its menu on the WinRust bar"></p>
<p align="center"><img src="media/levels.png" width="654" alt="The bin on the WinRust bar: empty, a quarter, half and completely full"></p>

If you used MiniBin, this does the same job: an icon that shows how full the bin is, a double-click to open or empty it, and a right-click for everything else.

## Features

- Five icons: empty, 25 %, 50 %, 75 % and full. Hover for the number of items and their size.
- Double-click opens the bin, or empties it if you prefer.
- Turn the question, the progress window and the sound on or off.
- Use your own `.ico` file for each level, or load a whole theme folder. The built-in icons match a light or dark bar.
- Looks at the bin every 1 to 60 seconds, for slower PCs.
- Pick the size that counts as full, or use the limit set in Windows.
- English, German, French, Spanish and Russian. Every text can be changed in the settings file.
- One portable exe. No admin rights, no network access.

With WinRust, it uses the bar's own colors, opens the bin in Rust Explorer when that replaces Explorer, follows the WinRust language, and adds its commands to the search card (Alt+Space).

## Install

1. Download `bar-bin-x64.zip` (or `bar-bin-arm64.zip`) from the [latest release](https://github.com/rix1337/winrust-bar-bin/releases/latest) and extract it to a folder you keep.
2. Run `bar-bin.exe` and choose **Yes** to start it with Windows.
3. If the icon is behind the bar's arrow, drag it onto the bar.

The exe is not signed, so SmartScreen may warn about it.

## Coming from MiniBin

Close MiniBin and turn off its autostart. To keep your icons, right-click Bar Bin, choose **Change icons → Load a theme folder…** and pick any icon in the theme's folder. Files are matched by `empty`, `25`, `50`, `75` and `full` in their names.

## Settings

Everything is in the right-click menu. The settings file is `%APPDATA%\Bar Bin\bar-bin.ini`. For a fully portable copy, put a `bar-bin.ini` next to the exe and it is used instead.

| Command | What it does |
|---|---|
| `bar-bin.exe` | Starts it |
| `bar-bin.exe --open` | Opens the Recycle Bin |
| `bar-bin.exe --empty` | Empties it, asking first if that is on |
| `bar-bin.exe --quit` | Closes it |
| `bar-bin.exe --uninstall` | Closes it and removes the autostart entry and the search commands |

## Remove

Run `bar-bin.exe --uninstall`, then delete its folder and `%APPDATA%\Bar Bin`.

## Build

`cargo build --release` on Windows with Rust 1.95 or later. `cargo test` also runs on other systems. `cargo run --example icons` redraws the pictures.

## License

[MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option. Bar Bin is a new program, not affiliated with MiniBin or its author, and contains none of its code or icons.
