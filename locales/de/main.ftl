# KiCad 3Dxplorer — Deutsch

## Allgemein

sample-board-name = Beispielplatine
default-stem = platine
file-view-name = { $stem }-3d-ansicht.png
file-sheet-name = { $stem }-A4-blatt.pdf
error-open = { $name } kann nicht geöffnet werden: { $error }
error-board = { $name }: { $error }
error-not-kicad = keine KiCad-Platinendatei (gefunden: '{ $kind }')
error-bad-image = ungültiges Bild
error-pdf-use-sheet = für PDF bitte den Export als A4-Blatt verwenden
notice-image-saved = Bild gespeichert: { $file } ({ $w }×{ $h })
notice-save-failed = Speichern fehlgeschlagen: { $error }
notice-sheet-preparing = A4-Blatt wird erstellt…
notice-sheet-saved = A4-Blatt gespeichert: { $file }

## Ansichten

preset-iso = 3D
preset-top = Oben
preset-bottom = Unten
preset-front = Vorne
preset-back = Hinten
preset-left = Links
preset-right = Rechts

## Darstellungsarten

style-solid = Volumen
style-solid-edges = Volumen mit Kanten
style-hidden-line = Ohne verdeckte Kanten
style-wireframe = Drahtmodell

## Lötstopplackfarben

mask-green = Grün
mask-red = Rot
mask-blue = Blau
mask-black = Schwarz
mask-white = Weiß
mask-purple = Violett

## Platinenseiten

side-top = Oben
side-bottom = Unten

## Menüs

menu-file = Datei
menu-view = Ansicht
menu-look = Darstellung
menu-help = Hilfe
file-open = Platine oder Projekt öffnen…
file-reload = Neu laden
file-sample = Beispielplatine öffnen (Tiny Tapeout)
file-save-image = Bild der Ansicht speichern…
file-save-image-2x = Bild in hoher Auflösung speichern (2×)…
file-sheet-header = A4-Blatt mit Schriftfeld (PDF, PNG oder JPG)
file-sheet-current = A4-Blatt exportieren: aktuelle Ansicht…
file-sheet-four = A4-Blatt exportieren: vier Ansichten maßstäblich…
file-quit = Beenden
view-fit = An Fenster anpassen
view-perspective = Perspektive
view-axes = Achsen anzeigen
view-style-header = Darstellungsart
view-measures-header = Messungen
measure-mode = Messmodus
measure-snap-menu = An Pads und Kanten einrasten
measure-clear-all-menu = Alle Messungen löschen
look-theme = Design
theme-system = Wie das System
theme-light = Hell
theme-dark = Dunkel
look-bg = Hintergrund der 3D-Ansicht
bg-auto = Folgt dem Design
look-language = Sprache
language-system = Wie das System ({ $name })
help-mouse = Maussteuerung
help-left = Linke Taste: Platine drehen
help-right = Rechte Taste oder Umschalt: verschieben
help-wheel = Mausrad: vergrößern / verkleinern
help-double = Doppelklick: auf ein Bauteil zentrieren
help-measure-click = Klick: erster Punkt, dann zweiter Punkt
help-measure-cancel = Rechte Taste: begonnenen Punkt verwerfen
help-example-credit = Beispielplatine: Tiny-Tapeout-4+-Demoboard von Pat Deegan
help-example-licence = Lizenz: Apache 2.0

## Werkzeugleiste

tb-open = Öffnen…
tb-open-tip = Eine Platine (.kicad_pcb) oder ein Projekt (.kicad_pro) öffnen
tb-reload-tip = Platine neu aus der Datei laden
tb-save = Bild speichern
tb-save-tip = Aktuelle Ansicht als PNG oder JPG speichern
tb-fit = Einpassen
tb-fit-tip = Ganze Platine zeigen
tb-style-tip = Darstellungsart: Volumen, mit Kanten, ohne verdeckte Kanten oder Drahtmodell
tb-measure = Messen
tb-measure-tip = Zwei Punkte der Platine anklicken, um ihren Abstand zu messen
tb-sheet = A4-Blatt
tb-sheet-tip = Ein A4-Blatt mit Schriftfeld exportieren (PDF, PNG oder JPG)
tb-sheet-current = Aktuelle Ansicht…
tb-sheet-four = Vier Ansichten maßstäblich…

## Seitenleiste

sec-view = Ansicht
sec-mask = Lackfarbe
sec-board = Platine
sec-measures = Messungen ({ $n })
sec-components = Bauteile ({ $n })
sw-components = Bauteile
sw-smd = SMD-Bauteile
sw-tht = Bedrahtete Bauteile
sw-models = 3D-Modelle (STEP / WRL)
sw-solder = Lötstellen
sw-solder-tip = Lot auf den Pads der bestückten Bauteile
sw-dnp = Nicht bestückte Bauteile (DNP)
sw-dnp-tip = Als „nicht bestücken“ markierte Bauteile so zeigen, als wären sie bestückt
sw-silk = Bestückungsdruck
sw-mask = Lötstopplack
sw-copper = Kupfer
sw-axes = Achsen
sw-gpu = Mit der Grafikkarte zeichnen
sw-gpu-tip = Die 3D-Ansicht mit der Grafikkarte (GPU) statt mit dem Prozessor zeichnen: bei großen Platinen viel schneller
sw-real = Realistische Darstellung
sw-real-tip = Beleuchtung je Pixel, glänzendes Metall und Lot, die ein Studio spiegeln, und Schatten (nur Grafikkarte)
sw-pt = Pfadverfolgung (bei Stillstand)
sw-pt-tip = Steht die Ansicht still, wird sie zu einem pfadverfolgten Bild verfeinert: Licht, das zwischen Bauteilen springt, echte Spiegelungen und weiche Schatten (Grafikkarte)
notice-gpu-failed = Grafikkarte nicht verfügbar: die 3D-Ansicht wird vom Prozessor gezeichnet
info-title = Titel
info-size = Abmessungen
info-thickness = Dicke
info-layers = Kupferlagen
info-components = Bauteile
info-tracks = Leiterbahnen
info-vias = Vias / Bohrungen
info-models = Gefundene 3D-Modelle
info-models-value = { $loaded } von { $total }
info-outline-estimated = Umriss nicht gefunden: geschätzte Form
tag-bottom = unten
tag-dnp = DNP
measure-delete-tip = Diese Messung löschen
measure-hint-off = Messmodus einschalten und dann zwei Punkte der Platine anklicken.
measure-hint-second = Zweiten Punkt anklicken (rechte Taste zum Abbrechen).
measure-hint-first = Ersten Punkt anklicken. Ziehen dreht die Ansicht weiterhin.
measure-snap = An Pads, Bohrungen und Kanten einrasten
measure-clear-all = Alle löschen

## Ausgewähltes Bauteil

sel-close = Schließen
sel-value = Wert
sel-footprint = Footprint
sel-side = Seite
sel-position = Position
sel-rotation = Drehung
sel-pads = Pads
sel-mounting = Montage
mount-tht = bedrahtet
mount-smd = oberflächenmontiert (SMD)
sel-model = 3D-Modell
model-missing = Datei nicht gefunden (einfacher Block)
model-box = keines (einfacher Block)
model-none = keines

## 3D-Ansicht und Statusleiste

hint-measure-second = Messen: zweiten Punkt anklicken  ·  Rechts: abbrechen  ·  Ziehen: drehen
hint-measure-first = Messen: ersten Punkt anklicken  ·  Ziehen: drehen  ·  Mausrad: Zoom
hint-default = Links: drehen  ·  Rechts / Umschalt: verschieben  ·  Mausrad: Zoom  ·  Doppelklick: zentrieren
status-selected = Ausgewählt: { $reference } ({ $value })
status-idle = Bauteil anklicken für Details · .kicad_pcb- oder .kicad_pro-Datei hierher ziehen
status-view = Ansicht: Gieren { $yaw }°, Neigung { $pitch }°, Abstand { $dist } mm
status-stats = { $tris } Dreiecke · { $ms } ms
status-pt = Pfadverfolgung: { $n } Samples

## Dateidialoge

dlg-open-title = KiCad-Platine öffnen
dlg-filter-both = KiCad-Platinen und -Projekte (*.kicad_pcb, *.kicad_pro)
dlg-filter-pcb = KiCad-Platinen (*.kicad_pcb)
dlg-filter-pro = KiCad-Projekte (*.kicad_pro)
dlg-filter-png = PNG-Bild (*.png)
dlg-filter-jpg = JPEG-Bild (*.jpg)
dlg-filter-pdf = PDF-Dokument (*.pdf)
dlg-save-image-title = Bild der Ansicht speichern
dlg-sheet-title = A4-Blatt exportieren

## A4-Blatt (in Großbuchstaben gedruckt)

sheet-view-top = Draufsicht
sheet-view-front = Vorderansicht
sheet-view-right = Seitenansicht rechts
sheet-view-3d = 3D-Ansicht (nicht maßstäblich)
sheet-scale-caption = { $view }  (Maßstab { $scale })
sheet-current-caption = Ansicht: { $style }
sheet-not-available = k. A.
sheet-drawn-with = Gezeichnet mit KiCad 3Dxplorer
cart-title = Titel
cart-revision = Revision
cart-file = Datei
cart-date = Datum
cart-company = Firma / Bemerkungen
cart-style = Darstellung
cart-scale = Maßstab
cart-units = Einheit
cart-format = Format
cart-sheet = Blatt

## Bauteile: Sichtbarkeit und Deckkraft

comp-eye-tip = Dieses Bauteil ein- oder ausblenden
comp-show-all = Alle einblenden
comp-hide-all = Alle ausblenden
comp-all-solid = Alle deckend
comp-status = { $hidden } ausgeblendet · { $faded } durchscheinend
sel-visible = Sichtbar
sel-opacity = Deckkraft
sel-isolate = Nur dieses zeigen

## Lichtfeld über der 3D-Ansicht
light-title = Licht
light-tip = Das Licht der realistischen Darstellung und der Pfadverfolgung ändern
light-studio = Studio
light-sun = Sonne
light-softbox = Softbox
light-overcast = Bewölkt
light-intensity = Stärke
light-position = Position
light-angles = Richtung { $az }°, Höhe { $el }°
light-pad-hint = Punkt ziehen: Mitte = von oben, Rand = flach, unten = von Ihrer Seite
light-reset = Zurück zum üblichen Licht
light-close = Schließen

## MCP server for AI agents
view-mcp = KI-Agenten dieses Fenster steuern lassen (MCP)
notice-mcp = Agent: { $tool }
notice-mcp-on = KI-Agenten können dieses Fenster jetzt steuern (MCP)
notice-mcp-off = KI-Agenten können dieses Fenster nicht mehr steuern
notice-mcp-failed = Agentensteuerung konnte nicht starten: { $error }
status-mcp-tip = Über kicad-3dxplorer --mcp verbundene KI-Agenten steuern dieses Fenster

## Menus: submenus with the current choice
view-presets = Vordefinierte Ansicht: { $current }
view-style-sub = Darstellungsstil: { $current }
look-theme-sub = Design: { $current }
look-bg-sub = Hintergrund der 3D-Ansicht: { $current }
look-language-sub = Sprache: { $current }

## Layer stack and nets
sec-layers = Lagenaufbau
sec-nets-plain = Netze
sec-nets = Netze ({ $n })
sw-stack = Lagenaufbau zeigen
sw-stack-tip = Die Platine als ihre Lagen zeichnen, maßstäblich: Kupfer, Isolierlagen, Lötstopplack, Bestückungsdruck
layers-explode = Auseinanderziehen
layer-solo = Nur diese
layer-prev = Lage darüber
layer-next = Lage darunter
layers-show-all = Alle Lagen zeigen
layer-opacity = Deckkraft
layer-color = Farbe
layer-visible-tip = Diese Lage zeigen oder ausblenden
layers-hint = Eine Lage wählen, um Farbe und Deckkraft zu ändern oder sie allein zu sehen; die Pfeile gehen von Lage zu Lage.
layers-off-hint = Den Lagenaufbau einschalten, um jede Lage der Platine zu sehen, sie auseinanderzuziehen und ihr Aussehen einzeln zu ändern.
kind-copper = Kupfer
kind-dielectric = Isolierlage
kind-mask = Lötstopplack
kind-silk = Bestückungsdruck
kind-paste = Lotpaste
nets-hint = Ein Netz anklicken, oder Kupfer in der Ansicht, um es auf allen Lagen hervorzuheben.
nets-none = Diese Platine hat keine Netze.
net-pads = { $n } Pads
net-info = { $pads } Pads · { $vias } Vias · { $len } mm Leiterbahn
net-layers = Lagen: { $layers }
net-clear = Hervorhebung aufheben
