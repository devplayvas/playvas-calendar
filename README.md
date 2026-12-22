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
| **Red days** | Saturdays, Sundays and Korean public holidays in red at every size, including lunar holidays and substitute holidays from 2025 to 2040 |
| **Light on memory** | Drawn directly with Direct2D on the CPU, without a browser engine or a graphics device |
| **Themes** | Glass, Hanji and Ink, each checked for readable contrast |

The calendar is in Korean.

## Status

In development. There is no download yet; the project can be built from source.

## Build

Requires Rust 1.88 or later. On Windows:

```
cargo build --release
```

On Linux or WSL, with [cargo-xwin](https://github.com/rust-cross/cargo-xwin):

```
cargo xwin build --release --target x86_64-pc-windows-msvc
```

Tests of the calendar rules and the layout run on any system:

```
cargo test -p playvas-calendar-core
```

`scripts/preview.sh` renders the calendar at any size to PNG files without opening a window.

## Project layout

| Folder | Contents |
|---|---|
| `crates/core` | Dates, holidays, layout, and the audit that checks layouts for overlaps, cut text and missing entries |
| `crates/render` | Direct2D drawing and themes |
| `crates/preview` | Command-line tool that renders and checks sizes |

## License

[GPL-3.0-or-later](LICENSE). The bundled Pretendard font is licensed under the [SIL Open Font License 1.1](assets/fonts/OFL.txt).
