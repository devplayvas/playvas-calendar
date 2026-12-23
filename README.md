<div align="center">

# Playvas Calendar

**A calendar that lives on the desktop, at any size.**

A free and open-source desktop calendar for Windows 10 and 11.

[![License](https://img.shields.io/badge/license-GPL--3.0--or--later-FF6B6B)](LICENSE)
![Platform](https://img.shields.io/badge/Windows-10%20%7C%2011%20%2864--bit%29-252c55)

<img src="docs/images/sizes.png" width="820" alt="The same calendar at eight sizes, from 960 by 680 down to 200 by 220 pixels">

</div>

<img src="docs/images/themes.png" alt="The six themes: Glass, Hanji, Line, Ink, Wall and Celadon">

## Features

| Feature | What it does |
|---|---|
| **Any size** | From 180 × 140 pixels to the whole screen. Text is laid out again for every size instead of being stretched: a large calendar shows times and titles, a small one shows dates and colour dots, a tall one adds a list of upcoming entries |
| **On the desktop** | Stays behind all other windows and in front of the wallpaper, also after Win+D. Moves and resizes by dragging, and can be locked so that clicks pass through |
| **Writing in a day** | Double-click a day, or click its plus sign, and write one line per entry. `15:30 bank` becomes an appointment, `[] milk` a to-do. Entries move to another day by dragging, also across months. Colours, undo and redo |
| **Quick entry from anywhere** | `Ctrl+Alt+N` opens one line over any program. `내일 오후 5시 케이크 찾기` is read as tomorrow at 17:00, shown before it is saved, next to what is already planned for that day. Dates such as `다음 주 화요일`, `말일`, `3일 뒤` and `1/5` are understood |
| **Calendar at the taskbar** | A click on the icon in the notification area opens a small calendar with the entries of the coming days and a line for a new one, also while windows cover the desktop |
| **Bring to front** | `Ctrl+Alt+V` lifts the calendar over the other windows and puts it back when another window is used |
| **Whole day at a glance** | Resting the mouse on a day whose entries do not all fit shows them all. The wheel moves by weeks, with Ctrl by months, and the name of the month opens a choice of months |
| **Hidden titles** | `Ctrl+Alt+G` replaces titles with bars, in every window and in notifications. The calendar can also be left out of screenshots and shared screens |
| **Shortcuts** | Can be changed or switched off. One that another program already uses is marked in the settings |
| **Repeating entries** | `매주 수 21:00 기타` repeats every Wednesday. Daily, weekly, monthly, yearly and lunar rules, with public holidays kept, left out or moved to the next working day. A change applies to one day, to all later days, or to all |
| **Several days** | `12/28~12/31 휴가` is drawn as one bar across the days. Dragging over empty days creates one, dragging its ends changes the days |
| **Reminders** | `30분 전 알림` shows a Windows notification with buttons to be reminded again or to check off a to-do. Reminders missed while the computer was off are shown together afterwards |
| **Details** | `Ctrl+D` or the arrow at the end of a line opens a window for the end time, place, link, memo, symbol and colour of an entry. A large calendar shows the place and the first line of the memo in the day |
| **To-dos without a day** | A column next to the days, with a memo below. A to-do is dragged onto a day once it is planned. Unfinished ones of past days are listed there too. The window grows by the width of the column, so the days keep their size |
| **Copies** | Dragging with Ctrl copies an entry to another day |
| **Trash** | Removed entries can be restored for 30 days |
| **Import and export** | Reads and writes iCalendar (`.ics`) and CSV files. The number of new entries, the days they cover and everything that cannot be taken over are shown first. Reading the same file again adds nothing twice, and one undo takes all of it back |
| **Days left** | `D-day 제주 여행` shows the days that are left next to the month. A click on it goes to the day |
| **Shift work** | An order such as `주간 주간 야간 야간 비번 휴무` or `DDEENNOO` is repeated over all days, with a colour for each shift. A new order can apply from today on and leaves the past as it was |
| **Search** | Finds entries by any part of the title and by initial consonants (`ㅎㅅ` finds `헬스`), separately for appointments, to-dos and counted days. The chosen one is shown in the calendar |
| **Themes** | Six, each with its own numbers, lines and mark for today. Glass takes its colours from the wallpaper behind it, and Line turns its text dark on a light one. Contrast is computed for the wallpaper, and the sheet gets denser where text would be hard to read. Follows the high contrast mode of Windows |
| **Past days** | Dimmed, so that what is still to come stands out. Finished to-dos move behind the others |
| **Red days** | Saturdays, Sundays and Korean public holidays in red in every theme and at every size, including lunar holidays and substitute holidays from 2025 to 2040 |
| **Lunar dates and solar terms** | Korean lunar dates from 1912 and the 24 solar terms from 1962, both to 2050. Computed from the JPL ephemeris DE440 and tested against the dates published by the Korea Astronomy and Space Science Institute. Shown for the first and fifteenth of a lunar month and for today, or for all days |
| **Light on memory** | Drawn directly with Direct2D on the CPU, without a browser engine or a graphics device. Nothing runs while nothing changes |
| **Local data** | Entries are kept in one SQLite file on the computer, with a daily copy of the last seven days that can be restored in the settings. No account and no network access |
| **Settings** | Theme, accent, opacity, text size, number of weeks, first day of the week, colour of Saturdays, lunar dates, numbers of the weeks, reminders and backups. Every change is shown at once |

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
| `crates/core` | Dates, holidays, lunar dates, rules for repeating entries and shifts, the text of an entry, matching for the search, the themes and how they follow the wallpaper, iCalendar and CSV files, layout of the calendar, the search and the settings, and the audit that checks layouts for overlaps, cut text and missing entries |
| `crates/store` | Entries, to-dos and settings, search, undo, the trash, backups, taking in and giving out files |
| `crates/render` | Direct2D drawing |
| `crates/app` | The desktop window, the windows for entries, their details, search and settings, notifications and the notification area icon |
| `crates/preview` | Command-line tool that renders and checks sizes |

## License

[GPL-3.0-or-later](LICENSE). The bundled fonts, Pretendard and two subsets for the name of the month made from Noto Serif CJK KR and Pretendard (`scripts/fonts.py`), are licensed under the [SIL Open Font License 1.1](assets/fonts/OFL.txt).
