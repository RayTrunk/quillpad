# Selbstaktualisierung von Hand testen

Der Test läuft ohne GitHub: Quillpad fragt einen lokalen Webserver nach einem erfundenen Release
`v9.9.9`. Die lokale Version ist 0.10.0 (`Cargo.toml`), 9.9.9 ist also immer neuer.

## 1. Testordner vorbereiten

Windows, in Git Bash im Projektordner:

```bash
cargo build --release
ISCC packaging/windows/quillpad.iss        # Installer landet in target/installer

mkdir -p /c/qtest && cd /c/qtest
cp <Projekt>/target/release/quillpad.exe quillpad-9.9.9-windows-x64.exe
cp <Projekt>/target/installer/quillpad-0.10.0-windows-x64-setup.exe quillpad-9.9.9-windows-x64-setup.exe
```

Linux (auf einem Linux-Rechner): ein bestehendes `quillpad-<version>-linux-x64.tar.gz` entpacken,
darin die Datei `quillpad-linux` durch den eigenen Build (`target/release/quillpad`) ersetzen, den
Ordner in `quillpad-9.9.9` umbenennen und packen. Der Ordner im Archiv muss `quillpad-9.9.9/` heißen,
die Programmdatei darin `quillpad-linux`.

```bash
tar czf quillpad-9.9.9-linux-x64.tar.gz quillpad-9.9.9
```

Prüfsummen (alle Dateien außer `latest.json`; Format `<hex>  <name>` oder `<hex> *<name>`):

```bash
sha256sum quillpad-9.9.9-* > SHA256SUMS.txt
```

`latest.json` (nur diese Felder werden gelesen: `tag_name`, `html_url`, `body`, und je Datei `name`,
`browser_download_url`, `size`; `size` darf fehlen). Nicht vorhandene Dateien weglassen:

```json
{
  "tag_name": "v9.9.9",
  "html_url": "http://127.0.0.1:8000/",
  "body": "Testrelease für die Selbstaktualisierung.",
  "assets": [
    { "name": "quillpad-9.9.9-windows-x64.exe",
      "browser_download_url": "http://127.0.0.1:8000/quillpad-9.9.9-windows-x64.exe", "size": 0 },
    { "name": "quillpad-9.9.9-windows-x64-setup.exe",
      "browser_download_url": "http://127.0.0.1:8000/quillpad-9.9.9-windows-x64-setup.exe", "size": 0 },
    { "name": "quillpad-9.9.9-linux-x64.tar.gz",
      "browser_download_url": "http://127.0.0.1:8000/quillpad-9.9.9-linux-x64.tar.gz", "size": 0 },
    { "name": "SHA256SUMS.txt",
      "browser_download_url": "http://127.0.0.1:8000/SHA256SUMS.txt", "size": 0 }
  ]
}
```

Dateinamen sind fest: `quillpad-<Version>-windows-x64.exe` (portabel),
`quillpad-<Version>-windows-x64-setup.exe` (Installer), `quillpad-<Version>-linux-x64.tar.gz`,
dazu `SHA256SUMS.txt`. Fehlt die gewählte Datei oder `SHA256SUMS.txt` im JSON, gibt es nur die
Download-Seite.

## 2. Server starten

```bash
cd /c/qtest && python -m http.server 8000
```

Das Fenster offen lassen. Zum Prüfen: `http://127.0.0.1:8000/latest.json` im Browser öffnen.

## 3. Quillpad mit Testadresse starten

`QUILLPAD_UPDATE_API` ist die volle Adresse der Release-JSON (ersetzt die GitHub-Abfrage).

Git Bash / Linux:

```bash
QUILLPAD_UPDATE_API=http://127.0.0.1:8000/latest.json ./quillpad.exe
```

PowerShell:

```powershell
$env:QUILLPAD_UPDATE_API = "http://127.0.0.1:8000/latest.json"; .\quillpad.exe
```

Dann **Hilfe → Nach Updates suchen …**. Es erscheint „Update verfügbar“ (Quillpad 9.9.9, du
verwendest 0.10.0) mit „Jetzt aktualisieren“, „Zur Download-Seite“, „Später“. Die Variable muss für
den Prozess gesetzt sein, der gestartet wird; der Neustart nach dem Update erbt sie.

## 4. Testfälle

### Portable Windows

1. `quillpad.exe` (Build 0.10.0) in einen frischen, beschreibbaren Ordner kopieren, z. B.
   `C:\qtest-portable`, und von dort mit der Variable starten. Mehrere Tabs öffnen, einen mit
   ungespeichertem Text.
2. Hilfe → Nach Updates suchen … → „Jetzt aktualisieren“. Anzeige „Lade herunter … x von y MB“,
   dann „Prüfe die Datei …“.
3. Erwartet: Quillpad schließt sich, die neue exe startet (Argument `--after-update <pid>`), die
   Tabs samt Ungespeichertem sind wieder da. Im Ordner liegt `quillpad.exe.old`.
4. Quillpad beenden und normal neu starten: `quillpad.exe.old` ist weg.

Erkennung: Eine exe zählt als Installation, wenn der Registry-Eintrag
`Software\Microsoft\Windows\CurrentVersion\Uninstall\{7C3E5A12-4B8D-4F2A-9E61-2D5C8B7A9F30}_is1`
(erst HKLM, dann HKCU) mit `InstallLocation` auf den Ordner der exe zeigt. Sonst gilt sie als
portabel, sofern der Ordner beschreibbar ist (sonst Hinweis, nur Download-Seite).

### Falsche Prüfsumme

In `SHA256SUMS.txt` ein Hex-Zeichen der passenden Zeile ändern, Quillpad neu starten, Update
anstoßen. Erwartet: Meldung „Die heruntergeladene Datei passt nicht zu ihrer Prüfsumme. Es wurde
nichts verändert.“; exe, Sitzung und Ordner unverändert, keine `.old`. Danach Zeile zurücksetzen.

### Prüfsummen fehlen im Release

Den `SHA256SUMS.txt`-Eintrag aus `latest.json` entfernen. Erwartet: Hinweis „Für dieses Release gibt
es keine Datei zur automatischen Installation. Bitte nutze die Download-Seite.“, nur „Zur
Download-Seite“ (kein „Jetzt aktualisieren“). Eintrag wieder einfügen.

### Abbrechen während des Downloads

Damit genug Zeit bleibt, die Testdatei groß machen (z. B. 500 MB an die exe anhängen; die
Prüfsumme danach neu berechnen). Während „Lade herunter …“ auf „Abbrechen“
klicken. Erwartet: Download stoppt, Quillpad läuft weiter, nichts im Zielordner geändert.

### „Sitzung merken“ aus, ungespeichertes Dokument

Optionen: „Offene Tabs und Ungespeichertes beim Beenden merken“ ausschalten, Text ändern (nicht
speichern), Update anstoßen. Erwartet: Beim Schließen für das Update fragt Quillpad nach dem
Speichern. „Abbrechen“ bricht das Update ab: Quillpad bleibt offen, Programmdatei unverändert.
Speichern bzw. Verwerfen lässt das Update weiterlaufen.

### Installer, Einzelbenutzer

Zuerst den 0.10.0-Installer (`target\installer\…-setup.exe`) ausführen, Auswahl „nur für mich“,
Quillpad aus dem Startmenü mit gesetzter Variable starten (Variable vorher in der Sitzung setzen,
z. B. aus der PowerShell die installierte `quillpad.exe` starten; den Ordner zeigt der Setup-Eintrag
unter „Apps“ bzw. die Verknüpfung im Startmenü).
Update anstoßen. Erwartet: Das Setup läuft still (`/SILENT /SUPPRESSMSGBOXES /NORESTART
/CURRENTUSER /QUILLPADUPDATE`), danach startet Quillpad neu (das Skript erkennt
`/QUILLPADUPDATE`). Unter „Einstellungen → Apps“ steht der Eintrag Quillpad; die Versionsnummer ist
0.10.0, siehe Hinweis unten.

### Installer, „für alle Benutzer“

Setup mit „für alle Benutzer“ ausführen (Adminabfrage), Quillpad aus `C:\Program Files\Quillpad`
mit der Variable starten, Update anstoßen. Das Setup wird mit `/ALLUSERS` gestartet.
- Adminabfrage (UAC) bestätigen: Update läuft durch, Quillpad startet neu.
- Adminabfrage ablehnen: Erwartet ist, dass die bisherige Version unverändert bleibt. Dieser Fall
  ist nicht automatisch getestet; bitte genau notieren, was Quillpad danach tut (läuft es weiter
  oder ist es geschlossen, startet es neu?).

### Linux

Alles auf echtem Linux (WSL hat keine Grafik), Server und Quillpad auf demselben Rechner.

1. Archiv entpacken, `./install.sh` ausführen (installiert nach `~/.local/bin/quillpad`).
2. `QUILLPAD_UPDATE_API=http://127.0.0.1:8000/latest.json ~/.local/bin/quillpad`, Update anstoßen.
   Erwartet: Datei wird ersetzt, Quillpad startet neu, Sitzung ist da. Auch ein Symlink auf die
   Datei wird aufgelöst. Es entsteht keine `.old`-Datei.
3. Eine Kopie als root in `/usr/local/bin/quillpad` ablegen
   (`sudo install -m 755 quillpad-linux /usr/local/bin/quillpad`), mit der Variable starten, Update
   anstoßen. Erwartet: Hinweis „Quillpad wurde über die Paketverwaltung installiert …“, kein
   „Jetzt aktualisieren“. Eine Datei, die einem anderen Benutzer als root gehört oder in einem
   nicht beschreibbaren Ordner liegt, zeigt stattdessen den Hinweis zur Programmdatei in diesem Ordner.

## Hinweis: die Version ändert sich nicht

Die „aktualisierte“ Datei ist in Wirklichkeit weiter ein 0.10.0-Build. Der Test beweist nur den
Ablauf (laden, prüfen, tauschen, neu starten), nicht die Versionsnummer. Quillpad meldet nach dem
Update daher erneut, dass 9.9.9 verfügbar ist. Dass getauscht wurde, zeigt der Zeitstempel der
Datei (bzw. `.old` beim portablen Fall), im Installer-Fall das Installationsdatum unter „Apps“.
Zum Beenden des Tests den Server stoppen und Quillpad ohne die Variable starten.
