# Registro delle versioni

Tutte le modifiche rilevanti di KiCad 3Dxplorer sono annotate qui.

## Come si numerano le versioni

Il progetto segue il [Versionamento Semantico](https://semver.org/lang/it/)
nella forma `MAGGIORE.MINORE.CORREZIONE`:

- **MAGGIORE** — cambiamenti che rompono qualcosa di esistente: opzioni da riga
  di comando tolte o rinominate, file esportati in un formato diverso,
  comportamenti cambiati in modo incompatibile.
- **MINORE** — funzioni nuove che non rompono nulla (un nuovo stile di disegno,
  un nuovo tipo di esportazione, una nuova sezione dell'interfaccia).
- **CORREZIONE** — errori corretti, miglioramenti di velocità o di aspetto
  senza funzioni nuove.

Finché la versione MAGGIORE è 0 il programma è considerato in sviluppo.

Ogni versione pubblicata è marcata in Git con un tag annotato `vMAGGIORE.MINORE.CORREZIONE`
(per esempio `v0.1.0`) sul commit che porta quel numero in `Cargo.toml`.
Il numero compare anche nel menu Aiuto del programma.

Le modifiche non ancora assegnate a una versione vanno sotto "Non rilasciato".

## Non rilasciato

## 0.3.1 — 28/12/2026

### Modificato
- Nuova icona del programma: una scheda verde in prospettiva con un chip e
  un'orbita, su un quadrato blu arrotondato. È inclusa nel file .exe (Esplora
  file, barra delle applicazioni, Alt+Tab) e compare nella barra del titolo.
  Disegnata da `tools/make_icon.py` (versioni semplificate per 16–32 pixel).
- Il file .exe riporta nome del prodotto, descrizione e versione nelle
  proprietà di Windows.

## 0.3.0 — 28/12/2026

### Aggiunto
- Ogni componente si può mostrare o nascondere (occhio nella lista dei
  componenti e interruttore "Visibile" nella scheda del componente).
- Opacità variabile per componente (cursore da 0 a 100%): il componente
  diventa trasparente e lascia vedere cosa c'è dietro; negli stili a linee
  ne mostra anche gli spigoli interni.
- Pulsanti "Mostra tutti", "Nascondi tutti", "Tutti opachi" e "Mostra solo
  questo"; conteggio dei componenti nascosti e trasparenti.
- Visibilità e opacità valgono anche per le immagini salvate, la tavola A4 e
  l'aggancio delle misure. Opzioni `--hide` e `--opacity` per le prove.

### Corretto
- Nomi lunghi di impronta e modello 3D non escono più dal riquadro del
  componente selezionato.

## 0.2.0 — 28/12/2026

### Aggiunto
- Interfaccia multilingua: inglese (lingua principale), italiano, francese,
  spagnolo, portoghese e tedesco.
- La lingua segue quella del sistema operativo oppure si sceglie a mano in
  Aspetto → Lingua; la scelta viene ricordata. Opzione `--lang` per le prove.
- Testi in file di traduzione esterni al codice (`locales/<lingua>/main.ftl`,
  formato Fluent), inclusi nel programma; una cartella `locales` accanto al
  programma li sostituisce senza ricompilare.
- Tavola A4, nomi dei file proposti, finestre di apertura e salvataggio e
  messaggi tradotti nella lingua scelta; lettere accentate disegnate anche
  sulla tavola.

### Librerie
- `fluent-bundle` (sistema di traduzione Fluent di Mozilla), `unic-langid`
  (codici di lingua), `sys-locale` (lingua del sistema operativo).

## 0.1.0 — 28/12/2026

Prima versione registrata in Git.

### Aggiunto
- Apertura di schede `.kicad_pcb` e di progetti `.kicad_pro` (apre la scheda
  collegata), con finestra di apertura filtrata e trascinamento dei file.
- Modelli 3D dei componenti dai file STEP e WRL; blocchi semplici quando un
  modello manca.
- Disegno 3D fatto dal programma su più processori, con supercampionamento da
  fermo, texture a più livelli e zone più nitide quando si avvicina la vista.
- Serigrafia, maschera di saldatura (sei colori) e rame; fori, vie e contorno.
- Viste predefinite (3D, sopra, sotto, fronte, retro, sinistra, destra),
  prospettiva o vista parallela, assi, selezione dei componenti con scheda
  informativa.
- Stili di disegno: solido, solido con spigoli, linee nascoste e wireframe.
- Misure sovrapposte alla vista 3D: due clic per misura, aggancio a piazzole,
  fori e spigoli della scheda, elenco con scostamenti ΔX, ΔY, ΔZ.
- Salvataggio della vista come PNG o JPG (anche a doppia risoluzione), con le
  misure.
- Tavola A4 con cornice e cartiglio (titolo, revisione, file, data, azienda,
  stile, scala), con la vista attuale o con quattro viste in scala quotate;
  salvataggio in PDF, PNG o JPG.
- Interfaccia GPUI-Kit: barra del titolo propria con i pulsanti della finestra,
  menu File / Vista / Aspetto / Aiuto, barra degli strumenti, barra laterale a
  sezioni apribili, lista dei componenti che occupa lo spazio libero.
- Temi chiaro, scuro o come il sistema, e sfondo della vista 3D separato.
- Opzioni da riga di comando per prove: `--screenshot`, `--export`, `--sheet`,
  `--bench`, `--style`, `--measure`, `--view`, `--camera`, `--zoom`, `--theme`.
