# Farbschema „Glas“ – Kurzdesign

## Zweck

Quillpad soll moderner wirken, angelehnt an Apples „Liquid Glass“ und die Human Interface
Guidelines (HIG), ohne das GUI-Framework zu wechseln (egui 0.31 bleibt; rust-glass ist ein
eigenständiges Framework in Version 0.4 und hätte einen kompletten Neubau bedeutet).

## Entscheidungen des Nutzers

- Neues Schema „Glas“ in Hell und Dunkel; die bestehenden neun Schemata bleiben, wie sie sind.

## Festlegungen (meine, vom Nutzer prüfbar)

- egui kann den Hintergrund hinter einer Fläche nicht weichzeichnen. Darum keine Transparenz über
  lesbarem Inhalt (HIG: Lesbarkeit vor Effekt). Der Glas-Eindruck entsteht aus:
  - einem weichen Farbverlauf als Fensterhintergrund, auf dem Menü-, Werkzeug-, Tab- und
    Statusleiste sowie die Seitenleisten ohne eigene Füllung liegen;
  - einer schwebenden, abgerundeten Werkzeugleiste mit heller Lichtkante oben und weichem Schatten;
  - Tabs als abgerundete „Pillen“ statt Karteireitern mit Akzentstrich;
  - deckenden, abgerundeten Menüs und Dialogen mit weichem Schatten und Lichtkante.
- Systemblau als Akzent (#007AFF hell, #0A84FF dunkel), Schriftfarben nach HIG-Art
  (fast schwarz bzw. fast weiß, gedämpft für Nebensachen).
- Schreibfeld und Tabelle bleiben deckend (weiß bzw. dunkel), Syntaxfarben wie Hell/Dunkel.
- Neue Installationen starten mit „Glas hell“; gespeicherte Einstellungen bleiben unverändert.
- Kontrast: Text- und Syntaxfarben erfüllen mindestens 4,5:1 auf ihrem Hintergrund (bestehende
  Tests gelten auch für Glas).

## Nicht-Ziele

- Keine echte Hintergrund-Unschärfe, kein Mica/Acrylic, kein neues Framework.
- Keine Änderung an Win98 und Hoher Kontrast.
