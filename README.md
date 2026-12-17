# Quillpad

**English** · [Deutsch](README.de.md) · [Français](README.fr.md)

A fast text editor for Windows and Linux, written in Rust with [egui](https://github.com/emilk/egui).

**Website:** https://raytrunk.github.io/quillpad/

![Quillpad](docs/screenshots/en-main.png)

## Features

- Tabs, split view with synchronised scrolling, sessions that keep unsaved text
- Syntax colouring for more than 100 languages, outline, overview map and project folder
- Search bar with live match counter, regular expressions and escape sequences; find and replace in files
- Multiple cursors, block selection, bookmarks, folding, line tools, number sequences
- Encodings (UTF-8, UTF-16, ANSI and other character sets) and line endings are kept when saving
- Printing straight from the app with a preview, syntax colours on white paper, line numbers, header and footer
- CSV and TSV files open as a table: edit cells, insert, delete and move rows and columns, filter and sort; delimiter and header row are detected automatically, and the file stays unchanged outside the fields you edit
- Reopen closed tabs with Ctrl+Shift+T, including their cursor position
- Format and check JSON and XML; encode and decode Base64, URL and HTML text
- Compare two files side by side with highlighted differences, word-level changes and jumping between them; Markdown preview next to the editor
- Spell checking with wavy underlines for German, English and French, suggestions in the context menu and a personal word list; further languages can be imported as a Thunderbird dictionary
- Customisable keyboard shortcuts and automatic saving
- Nine colour themes, including Solarized, Nord, Monokai, Sepia, High contrast and a Windows 98 look
- User interface in English, German and French (follows the system language)
- Notice when a new version is available (can be turned off)

![CSV file as a table](docs/screenshots/en-csv.png)

![Comparing two files](docs/screenshots/en-compare.png)

![Spell checking](docs/screenshots/en-spell.png)

![Themes](docs/screenshots/en-themes.png)

## Dictionaries

The spell checker uses Hunspell dictionaries that ship with Quillpad. Origin, version and licence of each one
are in `assets/dictionaries/<language>/SOURCE.md`, next to the licence texts:

- German (de-DE): igerman98 / frami, GNU GPL version 2 or 3 (version 3 is used)
- English (en-US): SCOWL, permissive SCOWL licence with the BSD and WordNet notices
- French (fr-FR): Grammalecte / dicollecte, Mozilla Public License 2.0

All three come from the LibreOffice dictionaries repository. More languages can be added under
Document, Spelling language, Import dictionary (a Thunderbird `.xpi` or an `.aff` and `.dic` pair).

## Download and install

Ready-made programs are available under [Releases](https://github.com/RayTrunk/quillpad/releases).

- **Windows:** `quillpad-<version>-windows-x64-setup.exe` installs Quillpad without administrator rights
  (optionally for all users), with a Start menu entry, “Open with” for text files and, if you like, an
  “Edit with Quillpad” context menu entry. If you prefer not to install anything, use the single `.exe`.
- **Linux:** unpack `quillpad-<version>-linux-x64.tar.gz` and run `./install.sh`; Quillpad then appears
  in the application menu and under “Open with”. Details in `README-LINUX.txt`.

The programs are not signed, so Windows SmartScreen asks for confirmation on first start.

## Build it yourself

Install Rust from [rustup.rs](https://rustup.rs), then:

```
cargo build --release
```

The program is then in `target/release/`. Run the tests with `cargo test`.
To build the Windows installer, run `ISCC packaging\windows\quillpad.iss` with
[Inno Setup](https://jrsoftware.org/isinfo.php) after the release build.

Translations live in `locales/<language>/*.toml`; a test makes sure every language has the same keys.

## License

© 2026 R. Trunk

Quillpad is free software: you can redistribute it and/or modify it under the terms of the
[GNU General Public License](LICENSE), version 3 or (at your option) any later version.
Quillpad is distributed without any warranty.
