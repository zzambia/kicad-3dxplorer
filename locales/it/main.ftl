# KiCad 3Dxplorer — Italiano

## Generale

sample-board-name = Scheda di esempio
default-stem = scheda
file-view-name = { $stem }-vista-3d.png
file-sheet-name = { $stem }-tavola-A4.pdf
error-open = Impossibile aprire { $name }: { $error }
error-board = { $name }: { $error }
error-not-kicad = non è un file di scheda KiCad (trovato '{ $kind }')
error-bad-image = immagine non valida
error-pdf-use-sheet = per il PDF usa l'esportazione della tavola A4
notice-image-saved = Immagine salvata: { $file } ({ $w }×{ $h })
notice-save-failed = Salvataggio non riuscito: { $error }
notice-sheet-preparing = Preparazione della tavola A4…
notice-sheet-saved = Tavola A4 salvata: { $file }

## Viste

preset-iso = 3D
preset-top = Sopra
preset-bottom = Sotto
preset-front = Fronte
preset-back = Retro
preset-left = Sinistra
preset-right = Destra

## Stili di disegno

style-solid = Solido
style-solid-edges = Solido con spigoli
style-hidden-line = Linee nascoste
style-wireframe = Wireframe

## Colori della maschera

mask-green = Verde
mask-red = Rosso
mask-blue = Blu
mask-black = Nero
mask-white = Bianco
mask-purple = Viola

## Lati della scheda

side-top = Sopra
side-bottom = Sotto

## Menu

menu-file = File
menu-view = Vista
menu-look = Aspetto
menu-help = Aiuto
file-open = Apri scheda o progetto…
file-reload = Ricarica
file-sample = Apri scheda di esempio (Tiny Tapeout)
file-save-image = Salva immagine della vista…
file-save-image-2x = Salva immagine ad alta risoluzione (2×)…
file-sheet-header = Tavola A4 con cartiglio (PDF, PNG o JPG)
file-sheet-current = Esporta tavola A4: vista attuale…
file-sheet-four = Esporta tavola A4: quattro viste in scala…
file-quit = Esci
view-fit = Adatta alla finestra
view-perspective = Prospettiva
view-axes = Mostra assi
view-style-header = Stile di disegno
view-measures-header = Misure
measure-mode = Modalità misura
measure-snap-menu = Aggancia a piazzole e spigoli
measure-clear-all-menu = Cancella tutte le misure
look-theme = Tema
theme-system = Come il sistema
theme-light = Chiaro
theme-dark = Scuro
look-bg = Sfondo della vista 3D
bg-auto = Segue il tema
look-language = Lingua
language-system = Come il sistema ({ $name })
help-mouse = Comandi del mouse
help-left = Tasto sinistro: ruota la scheda
help-right = Tasto destro o Maiusc: sposta
help-wheel = Rotella: avvicina / allontana
help-double = Doppio clic: centra un componente
help-measure-click = Clic: primo punto, poi secondo punto
help-measure-cancel = Tasto destro: annulla il punto iniziato
help-example-credit = Scheda di esempio: demo board Tiny Tapeout 4+ di Pat Deegan
help-example-licence = Licenza: Apache 2.0

## Barra degli strumenti

tb-open = Apri…
tb-open-tip = Apri una scheda (.kicad_pcb) o un progetto (.kicad_pro)
tb-reload-tip = Ricarica la scheda dal file
tb-save = Salva immagine
tb-save-tip = Salva la vista attuale come PNG o JPG
tb-fit = Adatta
tb-fit-tip = Mostra tutta la scheda
tb-style-tip = Stile di disegno: solido, con spigoli, linee nascoste o wireframe
tb-measure = Misura
tb-measure-tip = Clic su due punti della scheda per misurarne la distanza
tb-sheet = Tavola A4
tb-sheet-tip = Esporta un foglio A4 con cartiglio (PDF, PNG o JPG)
tb-sheet-current = Vista attuale…
tb-sheet-four = Quattro viste in scala…

## Barra laterale

sec-view = Visualizza
sec-mask = Colore maschera
sec-board = Scheda
sec-measures = Misure ({ $n })
sec-components = Componenti ({ $n })
sw-components = Componenti
sw-smd = Componenti SMD
sw-tht = Componenti a foro passante
sw-models = Modelli 3D (STEP / WRL)
sw-solder = Saldature
sw-solder-tip = Stagno sui pad dei componenti montati
sw-dnp = Componenti non montati (DNP)
sw-dnp-tip = Mostra i componenti segnati "da non montare" come se fossero montati
sw-silk = Serigrafia
sw-mask = Maschera di saldatura
sw-copper = Rame
sw-axes = Assi
sw-gpu = Disegna con la scheda grafica
sw-gpu-tip = Disegna la vista 3D con la scheda grafica (GPU) invece che con il processore: molto più veloce sulle schede grandi
sw-real = Aspetto realistico
sw-real-tip = Luce calcolata su ogni pixel, metallo e stagno lucidi che riflettono uno studio, e ombre (solo scheda grafica)
sw-pt = Path tracing (a vista ferma)
sw-pt-tip = Quando la vista si ferma, la raffina in un'immagine path tracing: luce che rimbalza tra i componenti, riflessi veri e ombre morbide (scheda grafica)
notice-gpu-failed = Scheda grafica non disponibile: la vista 3D è disegnata dal processore
info-title = Titolo
info-size = Dimensioni
info-thickness = Spessore
info-layers = Strati di rame
info-components = Componenti
info-tracks = Piste
info-vias = Vie / fori
info-models = Modelli 3D trovati
info-models-value = { $loaded } di { $total }
info-outline-estimated = Contorno non trovato: forma stimata
tag-bottom = sotto
tag-dnp = DNP
measure-delete-tip = Elimina questa misura
measure-hint-off = Attiva la modalità misura, poi fai clic su due punti della scheda.
measure-hint-second = Fai clic sul secondo punto (tasto destro per annullare).
measure-hint-first = Fai clic sul primo punto. Puoi ancora ruotare trascinando.
measure-snap = Aggancia a piazzole, fori e spigoli
measure-clear-all = Cancella tutte

## Componente selezionato

sel-close = Chiudi
sel-value = Valore
sel-footprint = Impronta
sel-side = Lato
sel-position = Posizione
sel-rotation = Rotazione
sel-pads = Piazzole
sel-mounting = Montaggio
mount-tht = foro passante
mount-smd = superficiale (SMD)
sel-model = Modello 3D
model-missing = file non trovato (blocco semplice)
model-box = nessuno (blocco semplice)
model-none = nessuno

## Vista 3D e barra di stato

hint-measure-second = Misura: clic sul secondo punto  ·  Destro: annulla  ·  Trascina: ruota
hint-measure-first = Misura: clic sul primo punto  ·  Trascina: ruota  ·  Rotella: zoom
hint-default = Sinistro: ruota  ·  Destro / Maiusc: sposta  ·  Rotella: zoom  ·  Doppio clic: centra
status-selected = Selezionato: { $reference } ({ $value })
status-idle = Clic su un componente per vederne i dettagli · trascina qui un file .kicad_pcb o .kicad_pro
status-view = Vista: yaw { $yaw }°, inclinazione { $pitch }°, distanza { $dist } mm
status-stats = { $tris } triangoli · { $ms } ms
status-pt = Path tracing: { $n } campioni

## Finestre dei file

dlg-open-title = Apri scheda KiCad
dlg-filter-both = Schede e progetti KiCad (*.kicad_pcb, *.kicad_pro)
dlg-filter-pcb = Schede KiCad (*.kicad_pcb)
dlg-filter-pro = Progetti KiCad (*.kicad_pro)
dlg-filter-png = Immagine PNG (*.png)
dlg-filter-jpg = Immagine JPEG (*.jpg)
dlg-filter-pdf = Documento PDF (*.pdf)
dlg-save-image-title = Salva immagine della vista
dlg-sheet-title = Esporta tavola A4

## Tavola A4 (stampata in maiuscolo)

sheet-view-top = Vista dall'alto
sheet-view-front = Vista frontale
sheet-view-right = Vista laterale destra
sheet-view-3d = Vista 3D (non in scala)
sheet-scale-caption = { $view }  (scala { $scale })
sheet-current-caption = Vista: { $style }
sheet-not-available = N.D.
sheet-drawn-with = Disegnato con KiCad 3Dxplorer
cart-title = Titolo
cart-revision = Revisione
cart-file = File
cart-date = Data
cart-company = Azienda / note
cart-style = Stile
cart-scale = Scala
cart-units = Unità
cart-format = Formato
cart-sheet = Foglio

## Componenti: visibilità e opacità

comp-eye-tip = Mostra o nascondi questo componente
comp-show-all = Mostra tutti
comp-hide-all = Nascondi tutti
comp-all-solid = Tutti opachi
comp-status = { $hidden } nascosti · { $faded } trasparenti
sel-visible = Visibile
sel-opacity = Opacità
sel-isolate = Mostra solo questo

## Pannello luce sopra la vista 3D
light-title = Luce
light-tip = Cambia la luce dell'aspetto realistico e del path tracing
light-studio = Studio
light-sun = Sole
light-softbox = Softbox
light-overcast = Nuvoloso
light-intensity = Intensità
light-position = Posizione
light-angles = Direzione { $az }°, altezza { $el }°
light-pad-hint = Trascina il punto: centro = dall'alto, bordo = radente, in basso = dal tuo lato
light-reset = Torna alla luce consueta
light-close = Chiudi

## MCP server for AI agents
view-mcp = Consenti agli agenti IA di controllare questa finestra (MCP)
notice-mcp = Agente: { $tool }
notice-mcp-on = Ora gli agenti IA possono controllare questa finestra (MCP)
notice-mcp-off = Gli agenti IA non possono più controllare questa finestra
notice-mcp-failed = Impossibile avviare il controllo degli agenti: { $error }
status-mcp-tip = Gli agenti IA collegati con kicad-3dxplorer --mcp controllano questa finestra

## Menus: submenus with the current choice
view-presets = Vista predefinita: { $current }
view-style-sub = Stile di disegno: { $current }
look-theme-sub = Tema: { $current }
look-bg-sub = Sfondo vista 3D: { $current }
look-language-sub = Lingua: { $current }

## Layer stack and nets
sec-layers = Strati della scheda
sec-nets-plain = Reti
sec-nets = Reti ({ $n })
sw-stack = Mostra gli strati
sw-stack-tip = Disegna la scheda come i suoi strati, in scala: rame, strati isolanti, solder mask, serigrafia
layers-explode = Esplodi
layer-solo = Solo questo
layer-prev = Strato sopra
layer-next = Strato sotto
layers-show-all = Mostra tutti gli strati
layer-opacity = Opacità
layer-color = Colore
layer-visible-tip = Mostra o nascondi questo strato
layers-hint = Scegli uno strato per cambiarne colore e opacità o vederlo da solo; le frecce passano da uno strato al successivo.
layers-off-hint = Attiva gli strati per vedere ogni strato della scheda, separarli e cambiarne l'aspetto uno per uno.
kind-copper = rame
kind-dielectric = strato isolante
kind-mask = solder mask
kind-silk = serigrafia
kind-paste = pasta saldante
nets-hint = Fai clic su una rete, o sul rame nella vista, per evidenziarla su tutti gli strati.
nets-none = Questa scheda non ha reti.
net-pads = { $n } pad
net-info = { $pads } pad · { $vias } via · { $len } mm di piste
net-layers = Strati: { $layers }
net-clear = Togli evidenziazione
