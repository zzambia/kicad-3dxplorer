# Example board: CM5 MINIMA REV3

KiCad 3Dxplorer opens this board as its example (**File → Open example
board**, or when started without a file).

- Design: **CM5 MINIMA REV3**, a carrier board for the Raspberry Pi Compute
  Module 5, by **Pierluigi Colangeli** (piecol).
- Source: <https://github.com/piecol/CM5_MINIMA_REV3>, commit
  `6d77314dbbc26c8f5735add30ccb0588816cb71a` (2026-01-22).
- Licence: **CERN Open Hardware Licence Version 2 – Strongly Reciprocal**
  (CERN-OHL-S-2.0), see [`LICENSE.txt`](LICENSE.txt). The design's own
  description is in [`README.md`](README.md).

The files here are unmodified copies from that repository:

- `CM5_MINIMA_3.kicad_pcb`, `CM5_MINIMA_3.kicad_pro`
- `CM5IO.3dshapes/10164227-1001a1rlf.stp`, `CM5IO.3dshapes/471511051.stp`,
  `CM5IO.3dshapes/FH12-22S-0.5SH.stp`
- `3d_lib/BM4B-SRSS-TB.step`
- `LICENSE.txt`, `README.md`

Only the 3D models the board shows are included. Two models the board
references but hides (`CM5IO.3dshapes/MTSSD03-67MSW337.STEP` and
`3d_lib/hailo8_m.2_key_m_2242_et_m2b_3d_model_2.1.STEP`) are left out to keep
the program small; they, the full design (schematics, production files) and
everything else are in the source repository. Some models the board refers to
were never published there (they point to the designer's own libraries), so
those parts are drawn as simple blocks. Standard parts use the 3D models of
the KiCad installed on the computer, if any.

KiCad 3Dxplorer is not made by or affiliated with the designer, KiCad or
Raspberry Pi.
