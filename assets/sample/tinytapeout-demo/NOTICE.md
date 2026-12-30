# Example board: Tiny Tapeout 4+ demo board

KiCad 3Dxplorer opens this board as its example (**File → Open example
board**, or when started without a file).

- Design: **TinyTapeout 4+ Demoboard**, rev 0.9.4, © 2023 Pat Deegan,
  Psychogenic Technologies, for the [Tiny Tapeout](https://tinytapeout.com)
  project (upstream: <https://github.com/TinyTapeout/tt-demo-pcb>).
- Licence: **Apache License 2.0**, see [`LICENSE.txt`](LICENSE.txt).
- Copied from the demo projects shipped with KiCad 10
  (`share/kicad/demos/tiny_tapeout`).

Files, all unmodified:

- `tinytapeout-demo.kicad_pcb`, `tinytapeout-demo.kicad_pro`, `LICENSE.txt`:
  the board, its project file and its licence.
- `tinytapeout-kicad-libs/3dmodels/`: the three 3D models of the board's own
  library that the board shows (Apache 2.0, as above).
- `kicad-3dmodels/`: the standard KiCad library 3D models the board uses
  (STEP versions from KiCad 10), so the example looks complete even without
  KiCad installed. The KiCad libraries are licensed under CC-BY-SA 4.0 with an
  exception for designs that use them, see
  <https://www.kicad.org/libraries/license/>.
  `Package_SO.3dshapes/SO-8_5.3x6.2mm_P1.27mm.step` is the library's
  `SOIC-8_5.3x6.2mm_P1.27mm.step`, under the name the board uses: the library
  renamed that package after the board was made.

The program finds these models by file name in the board's folder when the
board's own model paths (which point to a KiCad installation) do not lead to
a file. Schematics, documentation and production files are in the upstream
repository and in KiCad's demos.

KiCad 3Dxplorer is not made by or affiliated with Tiny Tapeout, Psychogenic
Technologies or KiCad.
