# KiCad 3Dxplorer — Português

## Geral

sample-board-name = Placa de exemplo
default-stem = placa
file-view-name = { $stem }-vista-3d.png
file-sheet-name = { $stem }-folha-A4.pdf
error-open = Não é possível abrir { $name }: { $error }
error-board = { $name }: { $error }
error-not-kicad = não é um ficheiro de placa KiCad (encontrado '{ $kind }')
error-bad-image = imagem inválida
error-pdf-use-sheet = para PDF, use a exportação da folha A4
notice-image-saved = Imagem guardada: { $file } ({ $w }×{ $h })
notice-save-failed = Falha ao guardar: { $error }
notice-sheet-preparing = A preparar a folha A4…
notice-sheet-saved = Folha A4 guardada: { $file }

## Vistas

preset-iso = 3D
preset-top = Superior
preset-bottom = Inferior
preset-front = Frente
preset-back = Traseira
preset-left = Esquerda
preset-right = Direita

## Estilos de desenho

style-solid = Sólido
style-solid-edges = Sólido com arestas
style-hidden-line = Linhas ocultas
style-wireframe = Aramado

## Cores da máscara

mask-green = Verde
mask-red = Vermelho
mask-blue = Azul
mask-black = Preto
mask-white = Branco
mask-purple = Roxo

## Faces da placa

side-top = Superior
side-bottom = Inferior

## Menus

menu-file = Ficheiro
menu-view = Ver
menu-look = Aparência
menu-help = Ajuda
file-open = Abrir placa ou projeto…
file-reload = Recarregar
file-sample = Abrir placa de exemplo (Tiny Tapeout)
file-save-image = Guardar imagem da vista…
file-save-image-2x = Guardar imagem em alta resolução (2×)…
file-sheet-header = Folha A4 com legenda (PDF, PNG ou JPG)
file-sheet-current = Exportar folha A4: vista atual…
file-sheet-four = Exportar folha A4: quatro vistas à escala…
file-quit = Sair
view-fit = Ajustar à janela
view-perspective = Perspetiva
view-axes = Mostrar eixos
view-style-header = Estilo de desenho
view-measures-header = Medidas
measure-mode = Modo de medição
measure-snap-menu = Encaixar em pads e arestas
measure-clear-all-menu = Apagar todas as medidas
look-theme = Tema
theme-system = Como o sistema
theme-light = Claro
theme-dark = Escuro
look-bg = Fundo da vista 3D
bg-auto = Segue o tema
look-language = Idioma
language-system = Como o sistema ({ $name })
help-mouse = Controlos do rato
help-left = Botão esquerdo: rodar a placa
help-right = Botão direito ou Shift: deslocar
help-wheel = Roda: aproximar / afastar
help-double = Duplo clique: centrar num componente
help-measure-click = Clique: primeiro ponto, depois segundo ponto
help-measure-cancel = Botão direito: cancelar o ponto iniciado
help-example-credit = Placa de exemplo: placa de demonstração Tiny Tapeout 4+ de Pat Deegan
help-example-licence = Licença: Apache 2.0

## Barra de ferramentas

tb-open = Abrir…
tb-open-tip = Abrir uma placa (.kicad_pcb) ou um projeto (.kicad_pro)
tb-reload-tip = Recarregar a placa a partir do ficheiro
tb-save = Guardar imagem
tb-save-tip = Guardar a vista atual como PNG ou JPG
tb-fit = Ajustar
tb-fit-tip = Mostrar a placa inteira
tb-style-tip = Estilo de desenho: sólido, com arestas, linhas ocultas ou aramado
tb-measure = Medir
tb-measure-tip = Clique em dois pontos da placa para medir a distância
tb-sheet = Folha A4
tb-sheet-tip = Exportar uma folha A4 com legenda (PDF, PNG ou JPG)
tb-sheet-current = Vista atual…
tb-sheet-four = Quatro vistas à escala…

## Barra lateral

sec-view = Ver
sec-mask = Cor da máscara
sec-board = Placa
sec-measures = Medidas ({ $n })
sec-components = Componentes ({ $n })
sw-components = Componentes
sw-smd = Componentes SMD
sw-tht = Componentes de furo passante
sw-models = Modelos 3D (STEP / WRL)
sw-solder = Soldas
sw-solder-tip = Solda nos pads dos componentes montados
sw-dnp = Componentes não montados (DNP)
sw-dnp-tip = Mostrar os componentes marcados "não montar" como se estivessem montados
sw-silk = Serigrafia
sw-mask = Máscara de solda
sw-copper = Cobre
sw-axes = Eixos
sw-gpu = Desenhar com a placa gráfica
sw-gpu-tip = Desenhar a vista 3D com a placa gráfica (GPU) em vez do processador: muito mais rápido em placas grandes
sw-real = Aspeto realista
sw-real-tip = Iluminação em cada píxel, metal e solda brilhantes que refletem um estúdio, e sombras (só placa gráfica)
sw-pt = Path tracing (vista parada)
sw-pt-tip = Quando a vista para, refina-se numa imagem por path tracing: luz a refletir entre componentes, reflexos reais e sombras suaves (placa gráfica)
notice-gpu-failed = Placa gráfica indisponível: a vista 3D é desenhada pelo processador
info-title = Título
info-size = Dimensões
info-thickness = Espessura
info-layers = Camadas de cobre
info-components = Componentes
info-tracks = Pistas
info-vias = Vias / furos
info-models = Modelos 3D encontrados
info-models-value = { $loaded } de { $total }
info-outline-estimated = Contorno não encontrado: forma estimada
tag-bottom = inferior
tag-dnp = DNP
measure-delete-tip = Eliminar esta medida
measure-hint-off = Ative o modo de medição e clique em dois pontos da placa.
measure-hint-second = Clique no segundo ponto (botão direito para cancelar).
measure-hint-first = Clique no primeiro ponto. Ainda pode rodar arrastando.
measure-snap = Encaixar em pads, furos e arestas
measure-clear-all = Apagar todas

## Componente selecionado

sel-close = Fechar
sel-value = Valor
sel-footprint = Footprint
sel-side = Face
sel-position = Posição
sel-rotation = Rotação
sel-pads = Pads
sel-mounting = Montagem
mount-tht = furo passante
mount-smd = de superfície (SMD)
sel-model = Modelo 3D
model-missing = ficheiro não encontrado (bloco simples)
model-box = nenhum (bloco simples)
model-none = nenhum

## Vista 3D e barra de estado

hint-measure-second = Medir: clique no segundo ponto  ·  Direito: cancelar  ·  Arrastar: rodar
hint-measure-first = Medir: clique no primeiro ponto  ·  Arrastar: rodar  ·  Roda: zoom
hint-default = Esquerdo: rodar  ·  Direito / Shift: deslocar  ·  Roda: zoom  ·  Duplo clique: centrar
status-selected = Selecionado: { $reference } ({ $value })
status-idle = Clique num componente para ver os detalhes · arraste para aqui um ficheiro .kicad_pcb ou .kicad_pro
status-view = Vista: guinada { $yaw }°, inclinação { $pitch }°, distância { $dist } mm
status-stats = { $tris } triângulos · { $ms } ms
status-pt = Path tracing: { $n } amostras

## Janelas de ficheiros

dlg-open-title = Abrir placa KiCad
dlg-filter-both = Placas e projetos KiCad (*.kicad_pcb, *.kicad_pro)
dlg-filter-pcb = Placas KiCad (*.kicad_pcb)
dlg-filter-pro = Projetos KiCad (*.kicad_pro)
dlg-filter-png = Imagem PNG (*.png)
dlg-filter-jpg = Imagem JPEG (*.jpg)
dlg-filter-pdf = Documento PDF (*.pdf)
dlg-save-image-title = Guardar imagem da vista
dlg-sheet-title = Exportar folha A4

## Folha A4 (impressa em maiúsculas)

sheet-view-top = Vista superior
sheet-view-front = Vista frontal
sheet-view-right = Vista lateral direita
sheet-view-3d = Vista 3D (fora de escala)
sheet-scale-caption = { $view }  (escala { $scale })
sheet-current-caption = Vista: { $style }
sheet-not-available = N/D
sheet-drawn-with = Desenhado com KiCad 3Dxplorer
cart-title = Título
cart-revision = Revisão
cart-file = Ficheiro
cart-date = Data
cart-company = Empresa / notas
cart-style = Estilo
cart-scale = Escala
cart-units = Unidades
cart-format = Formato
cart-sheet = Folha

## Componentes: visibilidade e opacidade

comp-eye-tip = Mostrar ou ocultar este componente
comp-show-all = Mostrar todos
comp-hide-all = Ocultar todos
comp-all-solid = Todos opacos
comp-status = { $hidden } ocultos · { $faded } transparentes
sel-visible = Visível
sel-opacity = Opacidade
sel-isolate = Mostrar só este

## Painel de luz sobre a vista 3D
light-title = Luz
light-tip = Mudar a luz do aspeto realista e do path tracing
light-studio = Estúdio
light-sun = Sol
light-softbox = Softbox
light-overcast = Nublado
light-intensity = Intensidade
light-position = Posição
light-angles = Direção { $az }°, altura { $el }°
light-pad-hint = Arraste o ponto: centro = por cima, borda = rasante, em baixo = do seu lado
light-reset = Voltar à luz habitual
light-close = Fechar

## MCP server for AI agents
view-mcp = Permitir que agentes de IA controlem esta janela (MCP)
notice-mcp = Agente: { $tool }
notice-mcp-on = Agora os agentes de IA podem controlar esta janela (MCP)
notice-mcp-off = Os agentes de IA já não podem controlar esta janela
notice-mcp-failed = Não foi possível iniciar o controlo por agentes: { $error }
status-mcp-tip = Os agentes de IA ligados com kicad-3dxplorer --mcp controlam esta janela

## Menus: submenus with the current choice
view-presets = Vista predefinida: { $current }
view-style-sub = Estilo de desenho: { $current }
look-theme-sub = Tema: { $current }
look-bg-sub = Fundo da vista 3D: { $current }
look-language-sub = Idioma: { $current }

## Layer stack and nets
sec-layers = Camadas da placa
sec-nets-plain = Redes
sec-nets = Redes ({ $n })
sw-stack = Mostrar as camadas
sw-stack-tip = Desenhar a placa como as suas camadas, à escala: cobre, camadas isolantes, máscara de solda, serigrafia
layers-explode = Separar
layer-solo = Só esta
layer-prev = Camada acima
layer-next = Camada abaixo
layers-show-all = Mostrar todas as camadas
layer-opacity = Opacidade
layer-color = Cor
layer-visible-tip = Mostrar ou ocultar esta camada
layers-hint = Escolha uma camada para mudar a cor e a opacidade, ou vê-la sozinha; as setas passam de uma camada para a seguinte.
layers-off-hint = Ative as camadas para ver cada camada da placa, separá-las e mudar o aspeto de cada uma.
kind-copper = cobre
kind-dielectric = camada isolante
kind-mask = máscara de solda
kind-silk = serigrafia
kind-paste = pasta de solda
nets-hint = Clique numa rede, ou no cobre da vista, para a destacar em todas as camadas.
nets-none = Esta placa não tem redes.
net-pads = { $n } pads
net-info = { $pads } pads · { $vias } vias · { $len } mm de pistas
net-layers = Camadas: { $layers }
net-clear = Deixar de destacar
