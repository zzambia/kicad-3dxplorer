# KiCad 3Dxplorer — Español

## General

sample-board-name = Placa de ejemplo
default-stem = placa
file-view-name = { $stem }-vista-3d.png
file-sheet-name = { $stem }-lamina-A4.pdf
error-open = No se puede abrir { $name }: { $error }
error-board = { $name }: { $error }
error-not-kicad = no es un archivo de placa KiCad (se encontró '{ $kind }')
error-bad-image = imagen no válida
error-pdf-use-sheet = para el PDF, usa la exportación de la lámina A4
notice-image-saved = Imagen guardada: { $file } ({ $w }×{ $h })
notice-save-failed = No se pudo guardar: { $error }
notice-sheet-preparing = Preparando la lámina A4…
notice-sheet-saved = Lámina A4 guardada: { $file }

## Vistas

preset-iso = 3D
preset-top = Superior
preset-bottom = Inferior
preset-front = Frontal
preset-back = Posterior
preset-left = Izquierda
preset-right = Derecha

## Estilos de dibujo

style-solid = Sólido
style-solid-edges = Sólido con aristas
style-hidden-line = Líneas ocultas
style-wireframe = Alámbrico

## Colores de la máscara

mask-green = Verde
mask-red = Rojo
mask-blue = Azul
mask-black = Negro
mask-white = Blanco
mask-purple = Morado

## Caras de la placa

side-top = Superior
side-bottom = Inferior

## Menús

menu-file = Archivo
menu-view = Ver
menu-look = Apariencia
menu-help = Ayuda
file-open = Abrir placa o proyecto…
file-reload = Recargar
file-sample = Abrir placa de ejemplo (Tiny Tapeout)
file-save-image = Guardar imagen de la vista…
file-save-image-2x = Guardar imagen en alta resolución (2×)…
file-sheet-header = Lámina A4 con cajetín (PDF, PNG o JPG)
file-sheet-current = Exportar lámina A4: vista actual…
file-sheet-four = Exportar lámina A4: cuatro vistas a escala…
file-quit = Salir
view-fit = Ajustar a la ventana
view-perspective = Perspectiva
view-axes = Mostrar ejes
view-style-header = Estilo de dibujo
view-measures-header = Medidas
measure-mode = Modo medición
measure-snap-menu = Ajustar a pads y aristas
measure-clear-all-menu = Borrar todas las medidas
look-theme = Tema
theme-system = Como el sistema
theme-light = Claro
theme-dark = Oscuro
look-bg = Fondo de la vista 3D
bg-auto = Sigue el tema
look-language = Idioma
language-system = Como el sistema ({ $name })
help-mouse = Controles del ratón
help-left = Botón izquierdo: girar la placa
help-right = Botón derecho o Mayús: desplazar
help-wheel = Rueda: acercar / alejar
help-double = Doble clic: centrar en un componente
help-measure-click = Clic: primer punto, luego segundo punto
help-measure-cancel = Botón derecho: cancelar el punto iniciado
help-example-credit = Placa de ejemplo: placa de demostración Tiny Tapeout 4+ de Pat Deegan
help-example-licence = Licencia: Apache 2.0

## Barra de herramientas

tb-open = Abrir…
tb-open-tip = Abrir una placa (.kicad_pcb) o un proyecto (.kicad_pro)
tb-reload-tip = Recargar la placa desde su archivo
tb-save = Guardar imagen
tb-save-tip = Guardar la vista actual como PNG o JPG
tb-fit = Ajustar
tb-fit-tip = Mostrar toda la placa
tb-style-tip = Estilo de dibujo: sólido, con aristas, líneas ocultas o alámbrico
tb-measure = Medir
tb-measure-tip = Haz clic en dos puntos de la placa para medir su distancia
tb-sheet = Lámina A4
tb-sheet-tip = Exportar una hoja A4 con cajetín (PDF, PNG o JPG)
tb-sheet-current = Vista actual…
tb-sheet-four = Cuatro vistas a escala…

## Barra lateral

sec-view = Ver
sec-mask = Color de la máscara
sec-board = Placa
sec-measures = Medidas ({ $n })
sec-components = Componentes ({ $n })
sw-components = Componentes
sw-smd = Componentes SMD
sw-tht = Componentes de inserción
sw-models = Modelos 3D (STEP / WRL)
sw-solder = Soldaduras
sw-solder-tip = Soldadura en los pads de los componentes montados
sw-dnp = Componentes no montados (DNP)
sw-dnp-tip = Mostrar los componentes marcados "no montar" como si estuvieran montados
sw-silk = Serigrafía
sw-mask = Máscara de soldadura
sw-copper = Cobre
sw-axes = Ejes
sw-gpu = Dibujar con la tarjeta gráfica
sw-gpu-tip = Dibujar la vista 3D con la tarjeta gráfica (GPU) en lugar del procesador: mucho más rápido en placas grandes
sw-real = Aspecto realista
sw-real-tip = Iluminación en cada píxel, metal y soldadura brillantes que reflejan un estudio, y sombras (solo tarjeta gráfica)
sw-pt = Trazado de caminos (vista quieta)
sw-pt-tip = Cuando la vista se detiene, se refina en una imagen por trazado de caminos: luz que rebota entre componentes, reflejos reales y sombras suaves (tarjeta gráfica)
notice-gpu-failed = Tarjeta gráfica no disponible: la vista 3D la dibuja el procesador
info-title = Título
info-size = Dimensiones
info-thickness = Espesor
info-layers = Capas de cobre
info-components = Componentes
info-tracks = Pistas
info-vias = Vías / taladros
info-models = Modelos 3D encontrados
info-models-value = { $loaded } de { $total }
info-outline-estimated = Contorno no encontrado: forma estimada
tag-bottom = inferior
tag-dnp = DNP
measure-delete-tip = Eliminar esta medida
measure-hint-off = Activa el modo medición y haz clic en dos puntos de la placa.
measure-hint-second = Haz clic en el segundo punto (botón derecho para cancelar).
measure-hint-first = Haz clic en el primer punto. Todavía puedes girar arrastrando.
measure-snap = Ajustar a pads, taladros y aristas
measure-clear-all = Borrar todas

## Componente seleccionado

sel-close = Cerrar
sel-value = Valor
sel-footprint = Huella
sel-side = Cara
sel-position = Posición
sel-rotation = Rotación
sel-pads = Pads
sel-mounting = Montaje
mount-tht = de inserción
mount-smd = superficial (SMD)
sel-model = Modelo 3D
model-missing = archivo no encontrado (bloque simple)
model-box = ninguno (bloque simple)
model-none = ninguno

## Vista 3D y barra de estado

hint-measure-second = Medir: clic en el segundo punto  ·  Derecho: cancelar  ·  Arrastrar: girar
hint-measure-first = Medir: clic en el primer punto  ·  Arrastrar: girar  ·  Rueda: zoom
hint-default = Izquierdo: girar  ·  Derecho / Mayús: desplazar  ·  Rueda: zoom  ·  Doble clic: centrar
status-selected = Seleccionado: { $reference } ({ $value })
status-idle = Haz clic en un componente para ver sus detalles · arrastra aquí un archivo .kicad_pcb o .kicad_pro
status-view = Vista: guiñada { $yaw }°, inclinación { $pitch }°, distancia { $dist } mm
status-stats = { $tris } triángulos · { $ms } ms
status-pt = Trazado de caminos: { $n } muestras

## Diálogos de archivo

dlg-open-title = Abrir placa KiCad
dlg-filter-both = Placas y proyectos KiCad (*.kicad_pcb, *.kicad_pro)
dlg-filter-pcb = Placas KiCad (*.kicad_pcb)
dlg-filter-pro = Proyectos KiCad (*.kicad_pro)
dlg-filter-png = Imagen PNG (*.png)
dlg-filter-jpg = Imagen JPEG (*.jpg)
dlg-filter-pdf = Documento PDF (*.pdf)
dlg-save-image-title = Guardar imagen de la vista
dlg-sheet-title = Exportar lámina A4

## Lámina A4 (impresa en mayúsculas)

sheet-view-top = Vista superior
sheet-view-front = Vista frontal
sheet-view-right = Vista lateral derecha
sheet-view-3d = Vista 3D (sin escala)
sheet-scale-caption = { $view }  (escala { $scale })
sheet-current-caption = Vista: { $style }
sheet-not-available = N/D
sheet-drawn-with = Dibujado con KiCad 3Dxplorer
cart-title = Título
cart-revision = Revisión
cart-file = Archivo
cart-date = Fecha
cart-company = Empresa / notas
cart-style = Estilo
cart-scale = Escala
cart-units = Unidades
cart-format = Formato
cart-sheet = Hoja

## Componentes: visibilidad y opacidad

comp-eye-tip = Mostrar u ocultar este componente
comp-show-all = Mostrar todos
comp-hide-all = Ocultar todos
comp-all-solid = Todos opacos
comp-status = { $hidden } ocultos · { $faded } transparentes
sel-visible = Visible
sel-opacity = Opacidad
sel-isolate = Mostrar solo este

## Panel de luz sobre la vista 3D
light-title = Luz
light-tip = Cambiar la luz del aspecto realista y del trazado de caminos
light-studio = Estudio
light-sun = Sol
light-softbox = Caja de luz
light-overcast = Nublado
light-intensity = Intensidad
light-position = Posición
light-angles = Dirección { $az }°, altura { $el }°
light-pad-hint = Arrastra el punto: centro = desde arriba, borde = rasante, abajo = de tu lado
light-reset = Volver a la luz habitual
light-close = Cerrar

## MCP server for AI agents
view-mcp = Permitir que agentes de IA controlen esta ventana (MCP)
notice-mcp = Agente: { $tool }
notice-mcp-on = Ahora los agentes de IA pueden controlar esta ventana (MCP)
notice-mcp-off = Los agentes de IA ya no pueden controlar esta ventana
notice-mcp-failed = No se pudo iniciar el control por agentes: { $error }
status-mcp-tip = Los agentes de IA conectados con kicad-3dxplorer --mcp controlan esta ventana

## Menus: submenus with the current choice
view-presets = Vista predefinida: { $current }
view-style-sub = Estilo de dibujo: { $current }
look-theme-sub = Tema: { $current }
look-bg-sub = Fondo de la vista 3D: { $current }
look-language-sub = Idioma: { $current }

## Layer stack and nets
sec-layers = Capas de la placa
sec-nets-plain = Redes
sec-nets = Redes ({ $n })
sw-stack = Mostrar las capas
sw-stack-tip = Dibujar la placa como sus capas, a escala: cobre, capas aislantes, máscara de soldadura, serigrafía
layers-explode = Separar
layer-solo = Solo esta
layer-prev = Capa superior
layer-next = Capa inferior
layers-show-all = Mostrar todas las capas
layer-opacity = Opacidad
layer-color = Color
layer-visible-tip = Mostrar u ocultar esta capa
layers-hint = Elige una capa para cambiar su color y opacidad, o verla sola; las flechas pasan de una capa a la siguiente.
layers-off-hint = Activa las capas para ver cada capa de la placa, separarlas y cambiar su aspecto una a una.
kind-copper = cobre
kind-dielectric = capa aislante
kind-mask = máscara de soldadura
kind-silk = serigrafía
kind-paste = pasta de soldar
nets-hint = Haz clic en una red, o en el cobre de la vista, para resaltarla en todas las capas.
nets-none = Esta placa no tiene redes.
net-pads = { $n } pads
net-info = { $pads } pads · { $vias } vías · { $len } mm de pistas
net-layers = Capas: { $layers }
net-clear = Dejar de resaltar
