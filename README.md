<div align="center">

# Playvas Calendar

**A calendar that lives on the desktop, at any size.**

A free and open-source desktop calendar for Windows 10 and 11.

[![License](https://img.shields.io/badge/license-GPL--3.0--or--later-FF6B6B)](LICENSE)
[![Download](https://img.shields.io/github/v/release/devplayvas/playvas-calendar?include_prereleases&label=download&color=6D5BFF)](https://github.com/devplayvas/playvas-calendar/releases)
![Platform](https://img.shields.io/badge/Windows-10%20%7C%2011%20%2864--bit%29-252c55)

<img src="docs/images/sizes.png" width="820" alt="The same calendar at eight sizes, from 960 by 680 down to 200 by 220 pixels">

</div>

<img src="docs/images/themes.png" alt="The 24 themes">

## Features

| Feature | What it does |
|---|---|
| **Any size** | From 180 × 140 pixels to the whole screen. Text is laid out again for every size instead of being stretched: a large calendar shows times and titles, a small one shows dates and colour dots, a tall one adds a list of upcoming entries |
| **On the desktop** | Stays behind all other windows and in front of the wallpaper, also after Win+D. Moves and resizes by dragging, and can be locked so that clicks pass through |
| **Adding by clicking** | Double-click a day, or its plus sign, and write a title. Date, time, repetition, reminders, colour and symbol are buttons that open a list to choose from, and the entry is already shown in the calendar while it is written. Enter adds it and leaves the window open for the next one. The entries of the day are listed above, to be changed, checked off or put in another order |
| **Or by writing** | `15:30 bank` or `매월 25일 rent` in the title sets the time or the repetition, and one button turns this off for a title that should stay as it is |
| **Moving** | Entries move to another day by dragging, also across months. Undo and redo |
| **Quick entry from anywhere** | `Ctrl+Alt+N` opens one line over any program. `내일 오후 5시 케이크 찾기` is read as tomorrow at 17:00, shown before it is saved, next to what is already planned for that day. Dates such as `다음 주 화요일`, `말일`, `3일 뒤` and `1/5` are understood |
| **Calendar at the taskbar** | A click on the icon in the notification area opens a small calendar with the entries of the coming days and a line for a new one, also while windows cover the desktop |
| **Bring to front** | `Ctrl+Alt+V` lifts the calendar over the other windows and puts it back when another window is used |
| **Whole day at a glance** | Resting the mouse on a day whose entries do not all fit shows them all. The wheel moves by weeks, with Ctrl by months, and the name of the month opens a choice of months |
| **Hidden titles** | `Ctrl+Alt+G` replaces titles with bars, in every window and in notifications. The calendar can also be left out of screenshots and shared screens |
| **Shortcuts** | Can be changed or switched off. One that another program already uses is marked in the settings |
| **Repeating entries** | The rules that fit the day are offered first, such as every third Wednesday. Daily, weekly, monthly, yearly and lunar rules, with public holidays kept, left out or moved to the next working day. A change applies to one day, to all later days, or to all |
| **Looks** | An entry can have a text colour, a bar, a marker or a filled background in any colour, bold or struck-out text and one of three sizes. The last five looks are kept to be used again, and Ctrl selects several entries to change them together |
| **Days with a colour and a sticker** | A day can have a background of adjustable strength and a sticker, on that day only, every month or every year. Red days keep their red number |
| **Several days** | An entry with a last day is drawn as one bar across the days. Dragging over empty days creates one, dragging its ends changes the days |
| **Reminders** | Any number of minutes, hours or days before. A Windows notification has buttons to be reminded again, and those of a to-do to check it off or to put it off by an hour or to the next day. To-dos of past days can also be shown on today until they are done. Reminders missed while the computer was off are shown together afterwards |
| **Details** | A place, a link that opens in the browser, a memo, an end time and a symbol. A large calendar shows the place and the first line of the memo in the day |
| **To-do sticker** | A sheet of paper on the desktop that is switched on and off, with its own place, size and one of six colours. It holds to-dos without a day and a memo, and lists the to-dos of past days, today, this week and the next. A to-do is dragged onto a day of the calendar once it is planned |
| **Copies** | Dragging with Ctrl copies an entry to another day |
| **Trash** | Removed entries can be restored for 30 days |
| **Import and export** | Reads and writes iCalendar (`.ics`) and CSV files. The number of new entries, the days they cover and everything that cannot be taken over are shown first. Reading the same file again adds nothing twice, and one undo takes all of it back |
| **Days left** | A D-day shows the days that are left next to the month. A click on it goes to the day |
| **Shift work** | An order such as `주간 주간 야간 야간 비번 휴무` or `DDEENNOO` is repeated over all days, with a colour for each shift. A new order can apply from today on and leaves the past as it was |
| **Search** | Finds entries by any part of the title and by initial consonants (`ㅎㅅ` finds `헬스`), separately for appointments, to-dos and counted days. The chosen one is shown in the calendar |
| **Themes** | 24, with paper, night skies, blossoms, pixels, frames and more, each with its own lines and mark for today. Drawings stay out of the way of the entries at every size. Glass takes its colours from the wallpaper behind it. Contrast is computed, and the sheet gets denser where text would be hard to read. Another theme every day, if wanted. Follows the high contrast mode of Windows |
| **Making a theme** | From one colour, two, or a picture of your own, with a pattern, days as lines, a grid or cards, corners, opacity, colours, a mark for today and a decoration. The calendar shows every change at once. Colours that could not be read are moved just as far as needed, and red days stay red. A theme can be written to one file and taken from one |
| **Typefaces and sizes** | 52 free Korean typefaces and every typeface of the computer, found by name or initial consonants and shown in their own letters. The month, the dates and the entries can each have a typeface and a size of their own. Letters are measured, so that a typeface with large or low letters stays within its line |
| **Past days** | Dimmed, so that what is still to come stands out. Finished to-dos move behind the others |
| **Red days** | Saturdays, Sundays and Korean public holidays in red in every theme and at every size, including lunar holidays and substitute holidays from 2025 to 2040 |
| **Lunar dates and solar terms** | Korean lunar dates from 1912 and the 24 solar terms from 1962, both to 2050. Computed from the JPL ephemeris DE440 and tested against the dates published by the Korea Astronomy and Space Science Institute. Shown for the first and fifteenth of a lunar month and for today, or for all days |
| **Light on memory** | Drawn directly with Direct2D on the CPU, without a browser engine or a graphics device. Nothing runs while nothing changes |
| **Several computers** | The calendars of several computers are brought together through a folder that is kept in step by OneDrive, Google Drive for desktop, Dropbox or a network drive. Each computer writes only files of its own, so nothing is overwritten. Changes to different parts of one entry are both kept, of two changes to the same part the later one, and an empty or missing folder never removes anything. Entries, to-dos, looks of days, shifts and own themes go along; size, place and the chosen theme stay with each computer |
| **Local data** | Entries are kept in one SQLite file on the computer, with a daily copy of the last seven days that can be restored in the settings. No account is needed, and there is no server of ours. The program uses the network for one thing only: a free typeface that is not on the computer, which is fetched from its public repository when it is chosen and used only if its SHA-256 checksum is the expected one |
| **Settings** | Theme, accent, opacity, typefaces, text sizes, number of weeks, first day of the week, colour of Saturdays, lunar dates, numbers of the weeks, reminders and backups. Every change is shown at once |

The calendar is in Korean.

## Installation

1. Download `PlayvasCalendar_<version>_x64-setup.exe` from [Releases](https://github.com/devplayvas/playvas-calendar/releases).
2. Run it. Administrator rights are not needed. The installer is not digitally signed, so Windows may show a SmartScreen warning; the SHA-256 checksum of every release is on its page.
3. Starting with Windows is switched on in the settings.

A later version is installed the same way and takes the place of the calendar that runs. Uninstalling leaves the entries in `%LOCALAPPDATA%\Playvas\Calendar`.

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

`scripts/setup.sh` builds the installer on Linux or WSL and needs [NSIS](https://nsis.sourceforge.io).

`scripts/preview.sh` renders the calendar at any size to PNG files without opening a window.

## Project layout

| Folder | Contents |
|---|---|
| `crates/core` | Dates, holidays, lunar dates, rules for repeating entries and shifts, the text of an entry, matching for the search, the themes and how they follow the wallpaper, iCalendar and CSV files, layout of the calendar, the search and the settings, and the audit that checks layouts for overlaps, cut text and missing entries |
| `crates/store` | Entries, to-dos and settings, search, undo, the trash, backups, taking in and giving out files, bringing several computers together |
| `crates/render` | Direct2D drawing |
| `crates/app` | The desktop window, the window of a day, the to-do sticker, search and settings, notifications and the notification area icon |
| `crates/preview` | Command-line tool that renders and checks sizes |
| `installer` | The installer, and the test that installs, updates and removes the program |

## License

[GPL-3.0-or-later](LICENSE). The bundled fonts, Pretendard and two subsets for the name of the month made from Noto Serif CJK KR and Pretendard (`scripts/fonts.py`), are licensed under the [SIL Open Font License 1.1](assets/fonts/OFL.txt). So are the 52 typefaces that can be fetched; the program holds only the letters of their names (`scripts/typefaces.py`), with the notices of their authors in [NAMES.txt](assets/fonts/NAMES.txt).
