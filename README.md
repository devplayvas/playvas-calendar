<div align="center">

# Playvas Calendar

**A calendar that lives on the desktop, at any size.**

A free and open-source desktop calendar for Windows 10 and 11.

[![License](https://img.shields.io/badge/license-GPL--3.0--or--later-FF6B6B)](LICENSE)
![Platform](https://img.shields.io/badge/Windows-10%20%7C%2011%20%2864--bit%29-252c55)

<img src="docs/images/sizes.png" width="820" alt="The same calendar at eight sizes, from 960 by 680 down to 200 by 220 pixels">

</div>

## Features

| Feature | What it does |
|---|---|
| **Any size** | From 180 × 140 pixels to the whole screen. Text is laid out again for every size instead of being stretched: a large calendar shows times and titles, a small one shows dates and colour dots, a tall one adds a list of upcoming entries |
| **On the desktop** | Stays behind all other windows and in front of the wallpaper, also after Win+D. Moves and resizes by dragging, and can be locked so that clicks pass through |
| **Quick entry** | Double-click a day and write one line per entry. `15:30 bank` becomes an appointment, `[] milk` a to-do. Entries move to another day by dragging, also across months. Colours, undo and redo |
| **Repeating entries** | `매주 수 21:00 기타` repeats every Wednesday. Daily, weekly, monthly, yearly and lunar rules, with public holidays kept, left out or moved to the next working day. A change applies to one day, to all later days, or to all |
| **Several days** | `12/28~12/31 휴가` is drawn as one bar across the days. Dragging over empty days creates one, dragging its ends changes the days |
| **Reminders** | `30분 전 알림` shows a Windows notification with buttons to be reminded again or to check off a to-do. Reminders missed while the computer was off are shown together afterwards |
| **Red days** | Saturdays, Sundays and Korean public holidays in red at every size, including lunar holidays and substitute holidays from 2025 to 2040 |
| **Lunar dates and solar terms** | Korean lunar dates from 1912 and the 24 solar terms from 1962, both to 2050. Computed from the JPL ephemeris DE440 and tested against the dates published by the Korea Astronomy and Space Science Institute |
| **Light on memory** | Drawn directly with Direct2D on the CPU, without a browser engine or a graphics device. Nothing runs while nothing changes |
| **Local data** | Entries are kept in one SQLite file on the computer, with a daily copy of the last seven days. No account and no network access |
| **Themes** | Glass, Hanji and Ink, each checked for readable contrast |

The calendar is in Korean.

## Status

In development. There is no download yet; the project can be built from source.

## Build

Requires Rust 1.89 or later. On Windows:

```
cargo build --release
```

On Linux or WSL, with [cargo-xwin](https://github.com/rust-cross/cargo-xwin):

```
cargo xwin build --release --target x86_64-pc-windows-msvc
```

Tests of the calendar rules and the layout run on any system:

```
cargo test -p playvas-calendar-core -p playvas-calendar-store
```

The program is a single file, `PlayvasCalendar.exe`. `--data <folder>` keeps the entries in another folder.

`scripts/preview.sh` renders the calendar at any size to PNG files without opening a window.

## Project layout

| Folder | Contents |
|---|---|
| `crates/core` | Dates, holidays, lunar dates, rules for repeating entries, the text of an entry, layout, and the audit that checks layouts for overlaps, cut text and missing entries |
| `crates/store` | Entries and settings, undo, backups |
| `crates/render` | Direct2D drawing and themes |
| `crates/app` | The desktop window, the entry window, notifications and the notification area icon |
| `crates/preview` | Command-line tool that renders and checks sizes |

## License

[GPL-3.0-or-later](LICENSE). The bundled Pretendard font is licensed under the [SIL Open Font License 1.1](assets/fonts/OFL.txt).
