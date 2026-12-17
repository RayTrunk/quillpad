# Quillpad

[English](README.md) · **Deutsch** · [Français](README.fr.md)

Ein schneller Texteditor für Windows und Linux, geschrieben in Rust mit [egui](https://github.com/emilk/egui).

**Webseite:** https://raytrunk.github.io/quillpad/

![Quillpad](docs/screenshots/de-main.png)

## Funktionen

- Tabs, geteilte Ansicht mit gemeinsamem Scrollen, Sitzungen mit ungespeichertem Text
- Syntaxfarben für über 100 Sprachen, Gliederung, Übersicht und Projektordner
- Suchleiste mit Live-Zähler, regulären Ausdrücken und Steuerzeichen; Suchen und Ersetzen in Dateien
- Mehrere Cursor, Blockauswahl, Lesezeichen, Einklappen, Zeilenwerkzeuge, Zahlenfolgen
- Kodierungen (UTF-8, UTF-16, ANSI und weitere Zeichensätze) und Zeilenenden bleiben beim Speichern erhalten
- Drucken direkt aus der App mit Vorschau, Syntaxfarben auf weißem Papier, Zeilennummern, Kopf- und Fußzeile
- CSV- und TSV-Dateien öffnen als Tabelle: Zellen bearbeiten, Zeilen und Spalten einfügen, löschen und verschieben, filtern und sortieren; Trennzeichen und Kopfzeile werden automatisch erkannt, außerhalb der bearbeiteten Felder bleibt die Datei unverändert
- Geschlossene Tabs mit Strg+Umschalt+T wieder öffnen, samt Cursorposition
- JSON und XML formatieren und prüfen; Text als Base64, URL und HTML kodieren und dekodieren
- Zwei Dateien nebeneinander vergleichen, mit hervorgehobenen Unterschieden, Wortänderungen und Sprung von Unterschied zu Unterschied; Markdown-Vorschau neben dem Editor
- Rechtschreibprüfung mit Wellenlinien für Deutsch, Englisch und Französisch, Vorschläge im Kontextmenü und eigene Wortliste; weitere Sprachen lassen sich als Thunderbird-Wörterbuch importieren
- Tastenkürzel anpassen und automatisch speichern
- Neun Farbdesigns, darunter Solarized, Nord, Monokai, Sepia, Hoher Kontrast und ein Windows-98-Look
- Oberfläche auf Englisch, Deutsch und Französisch (folgt der Systemsprache)
- Hinweis auf neue Versionen (abschaltbar)

![CSV-Datei als Tabelle](docs/screenshots/de-csv.png)

![Zwei Dateien vergleichen](docs/screenshots/de-compare.png)

![Rechtschreibprüfung](docs/screenshots/de-spell.png)

![Designs](docs/screenshots/de-themes.png)

## Wörterbücher

Die Rechtschreibprüfung nutzt Hunspell-Wörterbücher, die mit Quillpad ausgeliefert werden. Herkunft, Version und
Lizenz stehen je Sprache in `assets/dictionaries/<Sprache>/SOURCE.md`, daneben die Lizenztexte:

- Deutsch (de-DE): igerman98 / frami, GNU GPL Version 2 oder 3 (verwendet wird Version 3)
- Englisch (en-US): SCOWL, freizügige SCOWL-Lizenz mit den Hinweisen von BSD und WordNet
- Französisch (fr-FR): Grammalecte / dicollecte, Mozilla Public License 2.0

Alle drei stammen aus dem Repository der LibreOffice-Wörterbücher. Weitere Sprachen kommen über
Dokument, Sprache der Rechtschreibung, Wörterbuch importieren hinzu (eine Thunderbird-`.xpi` oder ein Paar aus `.aff` und `.dic`).

## Herunterladen und installieren

Fertige Programme gibt es unter [Releases](https://github.com/RayTrunk/quillpad/releases).

- **Windows:** `quillpad-<version>-windows-x64-setup.exe` installiert Quillpad ohne Administratorrechte
  (wahlweise für alle Benutzer) mit Startmenü-Eintrag, „Öffnen mit“ für Textdateien und auf Wunsch dem
  Kontextmenü „Mit Quillpad bearbeiten“. Wer nichts installieren will, nimmt die einzelne `.exe`.
- **Linux:** `quillpad-<version>-linux-x64.tar.gz` entpacken und `./install.sh` ausführen; Quillpad
  erscheint dann im Anwendungsmenü und unter „Öffnen mit“. Details in `LIESMICH-LINUX.txt`.

Die Programme sind nicht signiert; Windows SmartScreen fragt deshalb beim ersten Start nach.

## Selbst bauen

Rust von [rustup.rs](https://rustup.rs) installieren, dann:

```
cargo build --release
```

Das Programm liegt danach in `target/release/`. Tests laufen mit `cargo test`.
Den Windows-Installer baut nach dem Release-Build [Inno Setup](https://jrsoftware.org/isinfo.php):
`ISCC packaging\windows\quillpad.iss`.

Die Übersetzungen liegen in `locales/<sprache>/*.toml`; ein Test stellt sicher, dass alle Sprachen dieselben Schlüssel haben.

## Lizenz

© 2026 R. Trunk

Quillpad ist freie Software: Du kannst es unter den Bedingungen der
[GNU General Public License](LICENSE), Version 3 oder (nach deiner Wahl) jeder späteren Version,
weitergeben und verändern. Quillpad wird ohne jede Gewährleistung verbreitet.
