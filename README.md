<p align="center"><img src="media/icon.png" width="96" alt="Bar Bin"></p>
<h1 align="center">Bar Bin</h1>
<p align="center">A small Recycle Bin for the <a href="https://github.com/HuhDept/WinRust">WinRust</a> bar and the Windows tray.</p>

<p align="center"><img src="media/screenshot.png" width="424" alt="Bar Bin on the WinRust bar with a few files"> <img src="media/many.png" width="400" alt="Bar Bin on the Windows taskbar with many files, counted by type"></p>
<p align="center"><img src="media/levels.png" width="654" alt="The bin on the WinRust bar: empty, a quarter, half and completely full"></p>

If you used MiniBin, this does the same job with fewer buttons: an icon that shows how full the bin is. One click shows what is in it, a double-click empties it.

## Features

- Five icons: empty, 25 %, 50 %, 75 % and full. Hover for the number of items and their size.
- One click opens a small panel: the files when there are up to six, else how many of each type and how big. It has a big button that empties the bin and a small one that opens it.
- A double-click goes straight to emptying. Windows always asks first, and that cannot be turned off.
- A right-click has open and empty as well. In both places, **Disk Cleanup** opens the Windows tool that removes old updates and other leftovers, and **Optimize drives** opens the one for drives.
- The icons match a light or dark bar.
- English, German, French, Spanish and Russian. Every text can be changed in the settings file.
- One portable exe. No admin rights, no network access. Only Disk Cleanup asks for admin rights, because Windows needs them to remove its own files.

With WinRust, it uses the bar's own colors, opens the bin in Rust Explorer when that replaces Explorer, follows the WinRust language, and adds its commands to the search card (Alt+Space).

## Install or update

Download [`Install-Bar-Bin.cmd`](https://github.com/rix1337/winrust-bar-bin/releases/latest/download/Install-Bar-Bin.cmd) and double-click it. It gets the newest version, starts it, and lets it start with Windows. Run it again to update.

By hand: extract `bar-bin-x64.zip` (or `bar-bin-arm64.zip`) from the [latest release](https://github.com/rix1337/winrust-bar-bin/releases/latest) to a folder you keep, and run `bar-bin.exe`.

If the icon is behind the bar's arrow, drag it onto the bar. Nothing here is signed, so SmartScreen may warn about it.

## Coming from MiniBin

Close MiniBin and turn off its autostart.

## Settings

There is nothing you have to set. What can be changed is in `%APPDATA%\Bar Bin\bar-bin.ini`: the progress window, the sound, how often it looks, which size counts as full, your own icons, and every text. A saved change takes effect within seconds. For a fully portable copy, put a `bar-bin.ini` next to the exe and it is used instead.

| Command | What it does |
|---|---|
| `bar-bin.exe` | Starts it |
| `bar-bin.exe --show` | Opens or closes the panel |
| `bar-bin.exe --open` | Opens the Recycle Bin |
| `bar-bin.exe --empty` | Empties it, asking first |
| `bar-bin.exe --quit` | Closes it |
| `bar-bin.exe --uninstall` | Closes it and removes the autostart entry and the search commands |

## Remove

Run `bar-bin.exe --uninstall`, then delete its folder and `%APPDATA%\Bar Bin`.

## Build

`cargo build --release` on Windows with Rust 1.95 or later. `cargo test` also runs on other systems. `cargo run --example icons` redraws the pictures.

## License

[MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option. Bar Bin is a new program, not affiliated with MiniBin or its author, and contains none of its code or icons.
