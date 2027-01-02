# KiCad 3Dxplorer — Français

## Général

sample-board-name = Carte d'exemple
default-stem = carte
file-view-name = { $stem }-vue-3d.png
file-sheet-name = { $stem }-planche-A4.pdf
error-open = Impossible d'ouvrir { $name } : { $error }
error-board = { $name } : { $error }
error-not-kicad = ce n'est pas un fichier de carte KiCad (trouvé '{ $kind }')
error-bad-image = image non valide
error-pdf-use-sheet = pour le PDF, utilisez l'export de la planche A4
notice-image-saved = Image enregistrée : { $file } ({ $w }×{ $h })
notice-save-failed = Échec de l'enregistrement : { $error }
notice-sheet-preparing = Préparation de la planche A4…
notice-sheet-saved = Planche A4 enregistrée : { $file }

## Vues

preset-iso = 3D
preset-top = Dessus
preset-bottom = Dessous
preset-front = Face
preset-back = Arrière
preset-left = Gauche
preset-right = Droite

## Styles de dessin

style-solid = Plein
style-solid-edges = Plein avec arêtes
style-hidden-line = Lignes cachées
style-wireframe = Filaire

## Couleurs du vernis épargne

mask-green = Vert
mask-red = Rouge
mask-blue = Bleu
mask-black = Noir
mask-white = Blanc
mask-purple = Violet

## Faces de la carte

side-top = Dessus
side-bottom = Dessous

## Menus

menu-file = Fichier
menu-view = Affichage
menu-look = Apparence
menu-help = Aide
file-open = Ouvrir une carte ou un projet…
file-reload = Recharger
file-sample = Ouvrir la carte d'exemple (Tiny Tapeout)
file-save-image = Enregistrer une image de la vue…
file-save-image-2x = Enregistrer une image haute résolution (2×)…
file-sheet-header = Planche A4 avec cartouche (PDF, PNG ou JPG)
file-sheet-current = Exporter la planche A4 : vue actuelle…
file-sheet-four = Exporter la planche A4 : quatre vues à l'échelle…
file-quit = Quitter
view-fit = Ajuster à la fenêtre
view-perspective = Perspective
view-axes = Afficher les axes
view-style-header = Style de dessin
view-measures-header = Mesures
measure-mode = Mode mesure
measure-snap-menu = Accrocher aux pastilles et arêtes
measure-clear-all-menu = Effacer toutes les mesures
look-theme = Thème
theme-system = Comme le système
theme-light = Clair
theme-dark = Sombre
look-bg = Fond de la vue 3D
bg-auto = Suit le thème
look-language = Langue
language-system = Comme le système ({ $name })
help-mouse = Commandes de la souris
help-left = Bouton gauche : faire pivoter la carte
help-right = Bouton droit ou Maj : déplacer
help-wheel = Molette : zoom avant / arrière
help-double = Double-clic : centrer sur un composant
help-measure-click = Clic : premier point, puis second point
help-measure-cancel = Bouton droit : annuler le point commencé
help-example-credit = Carte d'exemple : carte de démo Tiny Tapeout 4+ de Pat Deegan
help-example-licence = Licence : Apache 2.0

## Barre d'outils

tb-open = Ouvrir…
tb-open-tip = Ouvrir une carte (.kicad_pcb) ou un projet (.kicad_pro)
tb-reload-tip = Recharger la carte depuis son fichier
tb-save = Enregistrer l'image
tb-save-tip = Enregistrer la vue actuelle en PNG ou JPG
tb-fit = Ajuster
tb-fit-tip = Afficher toute la carte
tb-style-tip = Style de dessin : plein, avec arêtes, lignes cachées ou filaire
tb-measure = Mesurer
tb-measure-tip = Cliquez sur deux points de la carte pour mesurer leur distance
tb-sheet = Planche A4
tb-sheet-tip = Exporter une feuille A4 avec cartouche (PDF, PNG ou JPG)
tb-sheet-current = Vue actuelle…
tb-sheet-four = Quatre vues à l'échelle…

## Panneau latéral

sec-view = Affichage
sec-mask = Couleur du vernis
sec-board = Carte
sec-measures = Mesures ({ $n })
sec-components = Composants ({ $n })
sw-components = Composants
sw-smd = Composants CMS
sw-tht = Composants traversants
sw-models = Modèles 3D (STEP / WRL)
sw-solder = Soudures
sw-solder-tip = Soudure sur les pastilles des composants montés
sw-dnp = Composants non montés (DNP)
sw-dnp-tip = Afficher les composants marqués « ne pas monter » comme s'ils étaient montés
sw-silk = Sérigraphie
sw-mask = Vernis épargne
sw-copper = Cuivre
sw-axes = Axes
sw-gpu = Dessiner avec la carte graphique
sw-gpu-tip = Dessiner la vue 3D avec la carte graphique (GPU) plutôt qu'avec le processeur : bien plus rapide sur les grandes cartes
sw-real = Rendu réaliste
sw-real-tip = Éclairage à chaque pixel, métal et soudure brillants reflétant un studio, et ombres (carte graphique uniquement)
sw-pt = Lancer de chemins (vue immobile)
sw-pt-tip = Quand la vue s'arrête, elle s'affine en image calculée par lancer de chemins : lumière rebondissant entre les composants, vrais reflets et ombres douces (carte graphique)
notice-gpu-failed = Carte graphique indisponible : la vue 3D est dessinée par le processeur
info-title = Titre
info-size = Dimensions
info-thickness = Épaisseur
info-layers = Couches de cuivre
info-components = Composants
info-tracks = Pistes
info-vias = Vias / trous
info-models = Modèles 3D trouvés
info-models-value = { $loaded } sur { $total }
info-outline-estimated = Contour introuvable : forme estimée
tag-bottom = dessous
tag-dnp = DNP
measure-delete-tip = Supprimer cette mesure
measure-hint-off = Activez le mode mesure, puis cliquez sur deux points de la carte.
measure-hint-second = Cliquez sur le second point (bouton droit pour annuler).
measure-hint-first = Cliquez sur le premier point. Vous pouvez encore faire pivoter en glissant.
measure-snap = Accrocher aux pastilles, trous et arêtes
measure-clear-all = Tout effacer

## Composant sélectionné

sel-close = Fermer
sel-value = Valeur
sel-footprint = Empreinte
sel-side = Face
sel-position = Position
sel-rotation = Rotation
sel-pads = Pastilles
sel-mounting = Montage
mount-tht = traversant
mount-smd = en surface (CMS)
sel-model = Modèle 3D
model-missing = fichier introuvable (bloc simple)
model-box = aucun (bloc simple)
model-none = aucun

## Vue 3D et barre d'état

hint-measure-second = Mesure : cliquez sur le second point  ·  Droit : annuler  ·  Glisser : pivoter
hint-measure-first = Mesure : cliquez sur le premier point  ·  Glisser : pivoter  ·  Molette : zoom
hint-default = Gauche : pivoter  ·  Droit / Maj : déplacer  ·  Molette : zoom  ·  Double-clic : centrer
status-selected = Sélection : { $reference } ({ $value })
status-idle = Cliquez sur un composant pour voir ses détails · déposez ici un fichier .kicad_pcb ou .kicad_pro
status-view = Vue : lacet { $yaw }°, inclinaison { $pitch }°, distance { $dist } mm
status-stats = { $tris } triangles · { $ms } ms
status-pt = Lancer de chemins : { $n } échantillons

## Boîtes de dialogue

dlg-open-title = Ouvrir une carte KiCad
dlg-filter-both = Cartes et projets KiCad (*.kicad_pcb, *.kicad_pro)
dlg-filter-pcb = Cartes KiCad (*.kicad_pcb)
dlg-filter-pro = Projets KiCad (*.kicad_pro)
dlg-filter-png = Image PNG (*.png)
dlg-filter-jpg = Image JPEG (*.jpg)
dlg-filter-pdf = Document PDF (*.pdf)
dlg-save-image-title = Enregistrer une image de la vue
dlg-sheet-title = Exporter la planche A4

## Planche A4 (imprimée en majuscules)

sheet-view-top = Vue de dessus
sheet-view-front = Vue de face
sheet-view-right = Vue de droite
sheet-view-3d = Vue 3D (hors échelle)
sheet-scale-caption = { $view }  (échelle { $scale })
sheet-current-caption = Vue : { $style }
sheet-not-available = N.D.
sheet-drawn-with = Dessiné avec KiCad 3Dxplorer
cart-title = Titre
cart-revision = Révision
cart-file = Fichier
cart-date = Date
cart-company = Société / notes
cart-style = Style
cart-scale = Échelle
cart-units = Unités
cart-format = Format
cart-sheet = Feuille

## Composants : visibilité et opacité

comp-eye-tip = Afficher ou masquer ce composant
comp-show-all = Tout afficher
comp-hide-all = Tout masquer
comp-all-solid = Tout opaque
comp-status = { $hidden } masqués · { $faded } transparents
sel-visible = Visible
sel-opacity = Opacité
sel-isolate = Afficher seulement celui-ci

## Panneau d'éclairage sur la vue 3D
light-title = Lumière
light-tip = Changer la lumière du rendu réaliste et du lancer de chemins
light-studio = Studio
light-sun = Soleil
light-softbox = Boîte à lumière
light-overcast = Couvert
light-intensity = Intensité
light-position = Position
light-angles = Direction { $az }°, hauteur { $el }°
light-pad-hint = Faites glisser le point : centre = au-dessus, bord = rasant, en bas = de votre côté
light-reset = Revenir à la lumière habituelle
light-close = Fermer

## MCP server for AI agents
view-mcp = Laisser les agents IA piloter cette fenêtre (MCP)
notice-mcp = Agent : { $tool }
notice-mcp-on = Les agents IA peuvent maintenant piloter cette fenêtre (MCP)
notice-mcp-off = Les agents IA ne peuvent plus piloter cette fenêtre
notice-mcp-failed = Le pilotage par agents n'a pas pu démarrer : { $error }
status-mcp-tip = Les agents IA connectés via kicad-3dxplorer --mcp pilotent cette fenêtre

## Menus: submenus with the current choice
view-presets = Vue prédéfinie : { $current }
view-style-sub = Style de dessin : { $current }
look-theme-sub = Thème : { $current }
look-bg-sub = Fond de la vue 3D : { $current }
look-language-sub = Langue : { $current }

## Layer stack and nets
sec-layers = Empilement des couches
sec-nets-plain = Équipotentielles
sec-nets = Équipotentielles ({ $n })
sw-stack = Afficher les couches
sw-stack-tip = Dessiner la carte comme ses couches, à l'échelle : cuivre, couches isolantes, vernis épargne, sérigraphie
layers-explode = Éclater
layer-solo = Seule
layer-prev = Couche au-dessus
layer-next = Couche en dessous
layers-show-all = Afficher toutes les couches
layer-opacity = Opacité
layer-color = Couleur
layer-visible-tip = Afficher ou masquer cette couche
layers-hint = Choisissez une couche pour changer sa couleur et son opacité, ou la voir seule ; les flèches passent d'une couche à l'autre.
layers-off-hint = Activez les couches pour voir chaque couche de la carte, les écarter et changer leur aspect une à une.
kind-copper = cuivre
kind-dielectric = couche isolante
kind-mask = vernis épargne
kind-silk = sérigraphie
kind-paste = pâte à braser
nets-hint = Cliquez sur une équipotentielle, ou sur du cuivre dans la vue, pour la mettre en évidence sur toutes les couches.
nets-none = Cette carte n'a pas d'équipotentielles.
net-pads = { $n } pastilles
net-info = { $pads } pastilles · { $vias } vias · { $len } mm de pistes
net-layers = Couches : { $layers }
net-clear = Ne plus mettre en évidence
