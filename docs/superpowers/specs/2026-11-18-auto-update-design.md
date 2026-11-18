# Auto-Update – Design

## Zweck

Heute zeigt Quillpad nur einen Hinweis auf eine neue Version und öffnet auf Knopfdruck die
Release-Seite im Browser; herunterladen, schließen und installieren muss der Nutzer selbst.
Ziel des Nutzers (wörtlich): „Ich möchte, dass es der User einfacher hat: Update-Hinweis,
Prüfung nach SHA und dann installieren.“

## Ziele

- Im bestehenden Update-Fenster ein Knopf „Jetzt aktualisieren“: Quillpad lädt die passende
  Datei vom GitHub-Release, prüft sie gegen `SHA256SUMS.txt` desselben Releases, installiert und
  startet neu – ohne Browser, ohne Handarbeit.
- Funktioniert für alle drei Installationsarten: Windows-Installer, portable Windows-exe, Linux.
- Ungespeicherte Arbeit geht nicht verloren: Das Update beendet Quillpad genau wie das Schließen
  des Fensters. Mit „Sitzung merken“ wird die Sitzung gesichert und nach dem Neustart
  wiederhergestellt; ohne kommt dieselbe Speichern-Abfrage wie beim Schließen.

## Nicht-Ziele

- Kein stilles Update ohne Zustimmung: installiert wird nur nach Klick auf „Jetzt aktualisieren“.
- Keine Code-Signatur der exe, kein eigener Signaturschlüssel (minisign o. Ä.) in dieser Runde.
- Keine Delta-Updates, kein Zurückrollen auf ältere Versionen, keine Beta-Kanäle.
- Keine Unterstützung für Paketmanager-Installationen unter Linux (Datei nicht beschreibbar →
  Rückfall auf die Download-Seite).

## Anti-Ziele (wäre ein Fehlschlag, auch wenn es „funktioniert“)

- Eine Datei wird installiert, deren SHA-256 nicht stimmt oder nicht in `SHA256SUMS.txt` steht.
- Nach einem abgebrochenen oder fehlgeschlagenen Update startet Quillpad nicht mehr.
- Ungespeicherter Text ist nach dem Update weg, ohne dass der Nutzer das so gewählt hat
  (z. B. „Nicht speichern“ in der Abfrage).
- Eine Installation „für alle Benutzer“ wird stillschweigend in eine Einzelbenutzer-Installation
  umgewandelt (oder umgekehrt).

## Einschränkungen

- Quillpad ist nicht signiert. Die SHA-Prüfung schützt vor beschädigten oder abgebrochenen
  Downloads, nicht vor einem übernommenen GitHub-Konto (Summen und Dateien kommen aus derselben
  Quelle). Das ist bewusst so akzeptiert.
- Release-Dateien heißen wie bisher: `quillpad-X.Y.Z-windows-x64-setup.exe`,
  `quillpad-X.Y.Z-windows-x64.exe`, `quillpad-X.Y.Z-linux-x64.tar.gz`, `SHA256SUMS.txt`
  (Format von `sha256sum`: `<hex> *<name>` oder `<hex>  <name>`). Im tar.gz liegt das Programm
  unter `quillpad-X.Y.Z/quillpad-linux`.
- Bestehende Update-Prüfung (`src/update.rs`, `ureq`, höchstens einmal am Tag, Dialog
  `Dialog::Update` in `src/ui_panels.rs`) bleibt die Grundlage.
- Texte dreisprachig (en/de/fr) in `locales/*/panels.toml`.
- Erst Versionen *ab* der, die dieses Feature enthält, können sich selbst aktualisieren; wer
  0.10.0 hat, installiert die nächste Version noch von Hand.

## Ansätze

- **A – überall die Programmdatei austauschen.** Ein Ablauf für alles. Nachteil: Bei
  Installer-Installationen bliebe der Eintrag unter Windows „Apps“ auf der alten Version, neue
  Dateizuordnungen kämen nie an, und „für alle Benutzer“ unter Programme scheitert ohne Adminrechte.
- **B – je nach Installationsart (gewählt).** Installer-Installation: neues Setup herunterladen,
  prüfen, im Hintergrund ausführen. Portable und Linux: Datei austauschen. Saubere Installation
  für Installer-Nutzer, einfacher Austausch für die anderen; dafür zwei Abläufe.
- **C – eigenes Update-Hilfsprogramm.** Unnötig, weil sich die laufende exe unter Windows
  umbenennen lässt und Linux das Ersetzen einer laufenden Datei ohnehin erlaubt.

Der Nutzer hat **B** gewählt.

## Ablauf

1. Prüfung wie bisher; bei neuerer Version erscheint das Update-Fenster. Neu darin: Knopf
   **„Jetzt aktualisieren“** (Hauptknopf), daneben weiter „Zur Download-Seite“ und „Später“.
2. Klick → das Fenster zeigt den Fortschritt (Herunterladen x von y MB, dann Prüfen, dann
   Installieren) und „Abbrechen“, solange noch nichts ersetzt wurde. Die Arbeit läuft in einem
   Hintergrund-Thread; die Oberfläche bleibt bedienbar.
3. Quillpad holt aus der Release-Antwort der GitHub-API (`assets[].name`,
   `assets[].browser_download_url`) die passende Datei und `SHA256SUMS.txt`.
4. Download in einen temporären Ordner (unter Windows `%TEMP%\quillpad-update`, unter Linux
   neben der Zieldatei, damit `rename` auf demselben Dateisystem bleibt).
5. SHA-256 der Datei berechnen und mit der Zeile für genau diesen Dateinamen in
   `SHA256SUMS.txt` vergleichen. Fehlt die Zeile oder stimmt sie nicht → Abbruch mit Meldung,
   Datei löschen, nichts verändern.
6. Vor dem Installieren beendet sich Quillpad über denselben Weg wie beim Schließen des Fensters
   (Entscheidung des Nutzers: „Wie beim Schließen“):
   - „Sitzung merken“ an: Sitzung und Sicherungen schreiben; ungespeicherte Dokumente bleiben
     als Sicherung erhalten und kommen nach dem Neustart wieder.
   - „Sitzung merken“ aus: dieselbe Speichern-Abfrage wie beim Schließen. Bricht der Nutzer sie
     ab, wird auch das Update abgebrochen; die Einstellung wird nicht übergangen.

   Dann:
   - **Installer-Installation (Windows):** Setup starten mit
     `/SILENT /SUPPRESSMSGBOXES /NORESTART /CLOSEAPPLICATIONS` und `/CURRENTUSER` bzw.
     `/ALLUSERS` passend zur bisherigen Installation; Quillpad beendet sich. Das Setup zeigt nur
     seinen Fortschrittsbalken; bei „für alle Benutzer“ fragt Windows nach Adminrechten. Nach
     dem Setup startet Quillpad neu (neuer Eintrag im Installer, der nur bei einem Update-Lauf
     greift).
   - **Portable (Windows):** laufende `quillpad.exe` in `quillpad.exe.old` umbenennen, neue
     Datei an ihren Platz, neue exe starten, alte beenden. Die neue Instanz löscht beim Start
     eine liegengebliebene `.old`.
   - **Linux:** `quillpad-linux` aus dem tar.gz entpacken, Rechte 755, per `rename` über die
     laufende Datei legen, neu starten.
7. Schlägt etwas vor dem Ersetzen fehl → Meldung, alles bleibt wie es war. Schlägt das Ersetzen
   fehl (Portable/Linux) → alte Datei zurückbenennen, Meldung.

## Erkennen der Installationsart

- **Windows, Installer:** neben `quillpad.exe` liegt `unins000.exe`. „Für alle Benutzer“, wenn
  das Programm unter `%ProgramFiles%` liegt, sonst Einzelbenutzer.
- **Windows, portable:** kein `unins000.exe`. Ist der Ordner nicht beschreibbar → Rückfall auf
  die Download-Seite.
- **Linux:** Dateiaustausch an `std::env::current_exe()`. Ordner nicht beschreibbar (z. B.
  `/usr/bin`) → Rückfall auf die Download-Seite.

Im Rückfall zeigt das Fenster statt „Jetzt aktualisieren“ den bisherigen Knopf zur
Download-Seite und einen kurzen Hinweis, warum.

## Festlegungen (meine Entscheidungen, vom Nutzer prüfbar)

- Knopf nur im Update-Fenster, keine automatische Installation im Hintergrund.
- Neue Crates: `sha2` (Prüfsumme), unter Linux zusätzlich `flate2` und `tar` (Entpacken).
- Für Tests lässt sich die Adresse der Release-API über eine Umgebungsvariable
  (`QUILLPAD_UPDATE_API`) auf einen lokalen Testserver umbiegen; im normalen Betrieb bleibt sie
  fest auf GitHub.

## Festlegungen nach der Durchsicht

- **Reihenfolge und Neustart.** Erst wenn sich Quillpad wirklich beendet (nach dem normalen
  Schließen-Ablauf, siehe unten), wird installiert. Dafür merkt sich die App ein „ausstehendes
  Update“, das den Schließen-Ablauf übersteht; bricht der Nutzer das Schließen ab, wird auch das
  Update abgebrochen (heruntergeladene Datei bleibt bis zum nächsten Versuch liegen).
  - Installer: Quillpad startet das Setup mit einem eigenen Schalter (z. B. `/QUILLPADUPDATE`) und
    beendet sich sofort. `/CLOSEAPPLICATIONS` entfällt. Das Setup startet Quillpad am Ende neu –
    nur wenn dieser Schalter gesetzt ist. Lehnt der Nutzer die Adminabfrage ab oder bricht das
    Setup ab, bleibt die alte Version unverändert installiert; Quillpad ist dann nur geschlossen
    und wird von Hand neu gestartet. Das gilt nicht als „startet nicht mehr“.
  - Portable/Linux: Datei austauschen, dann neue Version mit `--after-update <pid>` starten und
    sich beenden. Mit diesem Schalter wartet die neue Instanz, bis der alte Prozess weg ist, und
    überspringt die Weitergabe an eine laufende Instanz (`instance.rs`), damit sie nicht an die
    alte weiterreicht und verschwindet.
- **Installationsart unter Windows** über den Deinstallations-Eintrag in der Registry (AppId
  `{7C3E5A12-4B8D-4F2A-9E61-2D5C8B7A9F30}_is1`): unter HKLM → `/ALLUSERS`, unter HKCU →
  `/CURRENTUSER`; `InstallLocation` muss zum Ordner der laufenden exe passen. Kein passender
  Eintrag → portabel.
- **Dateiwahl.** Gesucht werden genau `quillpad-<Version aus dem Tag>-<plattform>…` und
  `SHA256SUMS.txt`. Fehlt eines davon → kein Installieren, Rückfall auf die Download-Seite mit
  Hinweis. Es wird nie eine ungeprüfte Datei installiert.
- **Download.** Weiterleitungen (GitHub → objects.githubusercontent.com) sind erlaubt; Zeitlimit
  für die Verbindung wie bisher, für das Lesen großzügig (Fortschritt sichtbar, Abbrechen
  möglich), Obergrenze 200 MB.
- **Linux-Ziel** ist `std::env::current_exe()` nach Auflösen von Symlinks (bei `install.sh`
  also `~/.local/bin/quillpad`), egal wie die Datei heißt. Ersetzt wird nur, wenn die Datei dem
  Benutzer gehört und ihr Ordner beschreibbar ist; sonst Rückfall auf die Download-Seite.
- **Tests.** Zielpfad der exe, Registry-Abfrage und Prozessstart werden für Tests von außen
  übergeben; automatisch geprüft werden SHA-Abgleich, Dateiwahl, Erkennen der Art, Austausch mit
  Zurückbenennen bei Fehler und das Entpacken. Der echte Lauf mit Setup und Neustart wird von Hand
  geprüft (mit einem lokalen Testserver über `QUILLPAD_UPDATE_API`, der auch die Dateien
  ausliefert).

## Dem Umsetzer überlassen

- Genaue Gestaltung der Fortschrittsanzeige im bestehenden Fenster.
- Wie der Neustart nach dem Setup im Installer ausgelöst wird (eigener Kommandozeilenschalter,
  `[Run]`-Eintrag mit Prüffunktion o. Ä.), solange ein normales Setup ohne Update-Lauf sich
  wie bisher verhält.
- Aufteilung in Module (z. B. `update/download.rs`, `update/install.rs`).
