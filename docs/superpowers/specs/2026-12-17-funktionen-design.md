# Neue Funktionen (Runde Dezember 2026) – Design

## Zweck

Nach dem Glas-Schema hat der Nutzer aus der Liste fehlender Funktionen gewählt:
2 Geschlossenen Tab wieder öffnen, 3 JSON/XML formatieren und prüfen, 4 Zwei Dateien
vergleichen, 5 Markdown-Vorschau, 6 Kodieren/Dekodieren, 7 Automatisch speichern,
8 Tastenkürzel anpassen, 10 Rechtschreibprüfung mit Hunspell-Wörterbüchern (wie Thunderbird).
Befehlspalette (1) und Makros (9) sind nicht Teil dieser Runde.

## Globale Vorgaben

- Alle Texte dreisprachig (de/en/fr) in `locales/*/…toml`.
- Nichts von Notepad++ oder Modern CSV übernehmen (Namen, Werte, Layout).
- Jede Textänderung ist genau ein Rückgängig-Schritt; schreibgeschützte Dokumente werden nicht
  verändert (Meldung wie bisher).
- Läuft unter Windows und Linux; neue Crates nur mit GPLv3-verträglicher Lizenz.
- Funktioniert in allen Farbschemata, Farben kommen aus `theme.rs`.
- Tests wie bisher in `src/tests.rs` bzw. Modultests; `cargo clippy` ohne neue Warnungen.

## Entscheidungen des Nutzers

- Rechtschreibung: Deutsch, Englisch, Französisch mitliefern; weitere Sprachen importierbar als
  Thunderbird-Wörterbuch (.xpi) oder .aff/.dic-Paar.
- Vergleich: in der vorhandenen geteilten Ansicht, nebeneinander, farbig, mit Sprung zum
  nächsten/vorigen Unterschied.
- Automatisch speichern: einstellbar, Standard aus.
- Markdown-Vorschau: rechte Hälfte der geteilten Ansicht, live.

## Die Funktionen

### 2 Geschlossenen Tab wieder öffnen
- Strg+Umschalt+T und Eintrag im Menü Datei. Merkt sich die zuletzt geschlossenen Tabs
  (höchstens 20) mit Pfad und Schreibmarke, nur Dateien mit Speicherort. Bereits offene
  Dateien werden nur aktiviert. Existiert die Datei nicht mehr → Meldung, Eintrag verfällt.
- Die Liste lebt nur für die laufende Sitzung.

### 3 JSON/XML formatieren und prüfen
- Menü Werkzeuge → Formatieren: „JSON schön einrücken“, „JSON kompakt“, „XML schön einrücken“,
  „XML kompakt“. Wirkt auf die Auswahl, ohne Auswahl auf das ganze Dokument.
- Einrückung folgt der Einstellung Tabs/Leerzeichen und Breite des Editors.
- JSON: Reihenfolge der Schlüssel bleibt erhalten (`serde_json` mit `preserve_order`), Zahlen
  bleiben textgleich (`arbitrary_precision`). XML: Kommentare, CDATA, Verarbeitungsanweisungen
  bleiben erhalten (z. B. `quick-xml`).
- Ungültige Eingabe → Meldung mit Zeile und Spalte; Schreibmarke springt dorthin; Text bleibt.

### 4 Zwei Dateien vergleichen
- Menü Ansicht (oder Werkzeuge) → „Vergleichen mit …“: wählt einen anderen offenen Tab. Das
  aktive Dokument steht links, das gewählte rechts in der geteilten Ansicht.
- Zeilenvergleich (`similar`); hinzugefügte, entfernte und geänderte Zeilen farbig hinterlegt
  (Farben je Schema in `theme.rs`, auch in Glas und Win98 lesbar). Innerhalb geänderter Zeilen
  dürfen die geänderten Wörter stärker markiert werden (dem Umsetzer überlassen).
- Gemeinsames Scrollen folgt der Zuordnung der Abschnitte, damit zusammengehörige Zeilen
  nebeneinander bleiben (ohne Leerzeilen in den Text einzufügen).
- F8 / Umschalt+F8: nächster / voriger Unterschied. Statusleiste zeigt „Unterschied n von m“
  bzw. „Keine Unterschiede“.
- Bearbeiten bleibt möglich; der Vergleich rechnet nach Änderungen neu (verzögert, große
  Dateien dürfen das Tippen nicht bremsen). „Vergleich beenden“ entfernt die Markierungen.

### 5 Markdown-Vorschau
- Ansicht → „Markdown-Vorschau“ (für Dokumente mit Sprache Markdown). Die rechte Hälfte der
  geteilten Ansicht zeigt die Vorschau des linken Dokuments, aktualisiert beim Tippen, scrollt
  ungefähr mit (anteilig reicht).
- Darstellung mit `egui_commonmark` (zu egui 0.31 passende Version), Farben des Schemas.
  Links öffnen im Browser. Keine Netzwerkzugriffe für Bilder; lokale Bilder relativ zur Datei
  sind erlaubt, wenn einfach machbar, sonst Platzhalter.

### 6 Kodieren/Dekodieren
- Werkzeuge → Kodieren: Base64 kodieren/dekodieren, URL (Prozent) kodieren/dekodieren,
  HTML-Entities kodieren/dekodieren. Auswahl, sonst ganzes Dokument; UTF-8.
- Ungültige Eingabe (z. B. kein Base64, Ergebnis kein UTF-8) → Meldung, Text bleibt.

### 7 Automatisch speichern
- Einstellungen: „Automatisch speichern“: Aus (Standard) / nach Tipp-Pause (2 s) / beim Wechsel
  in ein anderes Fenster (Fokusverlust).
- Nur Dokumente mit Speicherort, nicht schreibgeschützt, nicht unbenannt; keine Abfragen und
  Dialoge (Kodierungs-Verlust → nicht automatisch speichern, sondern beim normalen Speichern
  fragen). Wurde die Datei außen geändert, wird nicht überschrieben.

### 8 Tastenkürzel anpassen
- Das vorhandene Fenster „Tastenkürzel“ bekommt je Eintrag „Ändern“ (nächste Tastenkombination
  aufnehmen) und „Zurücksetzen“, dazu „Alle zurücksetzen“. Doppelte Belegung → Hinweis mit dem
  anderen Befehl; der Nutzer entscheidet (ersetzen oder abbrechen).
- Gespeichert in den Einstellungen als Abweichungen vom Standard. Menüs und Kontextmenüs zeigen
  das aktuelle Kürzel, nicht den festen Text.
- Kürzel, die egui als Zwischenablage-Ereignis liefert (Strg+C/X/V, Umschalt+Entf, Strg+Einfg,
  Umschalt+Einfg, Strg+Umschalt+C in der Tabelle), sind nicht änderbar und als solche gekennzeichnet.

### 10 Rechtschreibprüfung
- Hunspell-Wörterbücher über `spellbook` (reines Rust). Mitgeliefert: de-DE, en-US, fr-FR, in die
  exe eingebettet (die portable exe hat keinen Begleitordner); Quelle und Lizenz je Wörterbuch
  in `assets/dictionaries/` mit Lizenztext, Hinweis im Info-Fenster bzw. README.
- Import: Thunderbird-Wörterbuch (.xpi, ein Zip mit .aff/.dic) oder .aff/.dic-Paar; landet im
  Einstellungsordner unter `dictionaries/`.
- Rote Wellenlinie unter unbekannten Wörtern. Geprüft wird in Klartext und Markdown der ganze
  Text, in Programmiersprachen nur Kommentare und Zeichenketten (aus der Färbung). In der
  Tabellenansicht keine Prüfung.
- Ansicht → „Rechtschreibung prüfen“ (an/aus, Standard an für Klartext und Markdown).
  Dokument → „Sprache der Rechtschreibung“: je Dokument, Standard = Sprache der Oberfläche.
- Kontextmenü auf einem markierten Wort: bis zu fünf Vorschläge, „Zum Wörterbuch hinzufügen“
  (persönliche Wortliste im Einstellungsordner), „Ignorieren“ (für diese Sitzung).
- Prüfen darf das Tippen nicht bremsen: nur sichtbare Zeilen, Ergebnisse je Zeile
  zwischenspeichern, große Dateien (`doc.large`) nicht prüfen.

## Anti-Ziele

- Ein Formatieren, Kodieren oder Autospeichern verändert eine Datei, ohne dass ein Rückgängig
  möglich ist, oder überschreibt eine außen geänderte Datei.
- Rechtschreibprüfung oder Vergleich machen das Tippen in großen Dateien spürbar langsamer.
- Ein angepasstes Kürzel macht einen Befehl unerreichbar, ohne dass „Zurücksetzen“ hilft.

## Dem Umsetzer überlassen

- Genaue Menüplätze, Kürzel für Markdown-Vorschau und „Vergleichen mit …“ (frei und nicht von
  Notepad++), Modulaufteilung, Farbwerte innerhalb der Kontrastregeln.
