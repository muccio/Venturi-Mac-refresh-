# Guida Completa a Venturi MCP (Installazione, Strumenti ed Esempi Pratici)

**Venturi** integra nativamente un server **Model Context Protocol (MCP)** da **65 strumenti** che consente a qualsiasi agente AI (Claude Code, Claude Desktop, Cursor, Antigravity, Windsurf, ecc.) di controllare l'intero video editor: importazione media, montaggio multi-traccia, riordino tracce video/audio, rimozione pause, **20 transizioni GPU Shadertoy**, **Rimozione Sfondo AI (BEN3)**, **Chroma Key GPU**, **Shadertoy**, **P5.js**, **Audio Envelope Generator (FFT + rilevatore picchi)**, keyframe, mixer audio, controllo visivo dei frame ed export finale.

---

## 1. Come funziona Venturi MCP

Venturi supporta **due modalità** di collegamento MCP (entrambe su `stdin/stdout`):

| Modalità | Comando | Quando usarla |
|---|---|---|
| **Headless (senza finestra)** | `vv-app mcp [progetto.vvproj]` | Automazioni in background, script batch, Windows (dove `--attach` non usa socket Unix). L'agente lavora su un proprio progetto e salva con `save_project`. |
| **Attached (finestra aperta)** | `vv-app mcp --attach [--pid N]` | Lavoro interattivo: vedi in tempo reale ogni modifica nella finestra di Venturi che hai aperta, puoi fare Undo/Redo e dire all'agente *"applica un Chroma Key alla clip selezionata"*. (macOS e Linux) |

---

## 2. Dove si trova l'eseguibile di Venturi

- **macOS (Apple Silicon, dal DMG):**
  ```
  /Applications/Venturi.app/Contents/MacOS/vv-app
  ```
- **Windows (x64 portabile, dallo ZIP):**
  ```
  C:\Percorso\Venturi\Venturi.exe
  ```
  *(Nota: su Windows usa la modalità **Headless**; la modalità `--attach` via Unix socket è disponibile su macOS e Linux.)*
- **Linux (AppImage o installer):**
  ```
  ~/.local/bin/venturi
  ```
  oppure `/percorso/Venturi-x86_64.AppImage`
- **Compilato da sorgente:**
  ```
  /percorso/repo/target/release/vv-app
  ```

---

## 3. Installazione e configurazione nei client MCP

### Abilitare la modalità *Attached* nella finestra di Venturi (macOS / Linux)

1. Apri **Venturi**.
2. Vai su **Impostazioni → Integrazioni** e attiva **"Consenti agli agenti AI di lavorare in questa finestra (MCP)"** (l'impostazione resta attiva ai riavvii).
   - In alternativa, per una singola sessione, avvia Venturi da terminale con `--mcp`:
     ```sh
     /Applications/Venturi.app/Contents/MacOS/vv-app --mcp
     ```
3. Quando un agente è connesso, nella barra superiore compare il badge arancione **● MCP** (il tooltip mostra l'ultimo tool chiamato).
4. Se hai più finestre di Venturi aperte, puoi specificare quale agganciare con `--pid <PID>`.

---

### A. Claude Code (CLI)

**Modalità Attached (macOS):**
```sh
claude mcp add venturi -- /Applications/Venturi.app/Contents/MacOS/vv-app mcp --attach
```

**Modalità Headless (macOS):**
```sh
claude mcp add venturi -- /Applications/Venturi.app/Contents/MacOS/vv-app mcp
```

**Modalità Headless (Windows PowerShell):**
```powershell
claude mcp add venturi -- "C:\Venturi\Venturi.exe" mcp
```

---

### B. Claude Desktop (`claude_desktop_config.json`)

- **macOS:** `~/Library/Application Support/Claude/claude_desktop_config.json`
- **Windows:** `%APPDATA%\Claude\claude_desktop_config.json`

**Esempio macOS (Attached alla finestra aperta):**
```json
{
  "mcpServers": {
    "venturi": {
      "command": "/Applications/Venturi.app/Contents/MacOS/vv-app",
      "args": ["mcp", "--attach"]
    }
  }
}
```

**Esempio Windows (Headless):**
```json
{
  "mcpServers": {
    "venturi": {
      "command": "C:\\Venturi\\Venturi.exe",
      "args": ["mcp"]
    }
  }
}
```

---

### C. Cursor / Antigravity / Windsurf / Client MCP generici

Aggiungi il blocco nel file di configurazione MCP del client (es. `.cursor/mcp.json` o `mcp_config.json`):

```json
{
  "mcpServers": {
    "venturi": {
      "command": "/Applications/Venturi.app/Contents/MacOS/vv-app",
      "args": ["mcp", "--attach"]
    }
  }
}
```

*(Per lavorare su un progetto già esistente in headless senza aprire l'UI, passa il percorso del `.vvproj` come argomento: `["mcp", "/percorso/progetto.vvproj"]`.)*

### Verifica rapida del funzionamento

Dopo aver riavviato il client MCP, chiedi semplicemente all'agente:

> *"Controlla lo stato del progetto aperto in Venturi con `get_project` e dimmi quali timeline e tracce ci sono."*

---

## 4. Riferimento completo dei 65 strumenti MCP

### Convenzioni importanti
- **ID sempre come stringhe decimali** (`"1"`, `"42"`, ...), presi dalle risposte di `get_project` / `get_timeline`.
- **Tempi in frame interi** (gli FPS della timeline sono in `get_timeline`). Solo `source_in`/`source_out` e `get_audio_levels(media_id)` usano frame del media sorgente.
- **Tracce**: `V1`, `V2`, ... (video: indice più alto = **sopra** in compositing) e `A1`, `A2`, ... (audio).
- **Revisione ottimistica (`if_revision`)**: ogni risposta include `revision`; passandolo nelle modifiche eviti conflitti se modifichi a mano la timeline mentre l'agente lavora.
- **Undo atomico**: ogni chiamata MCP corrisponde a 1 solo passo nella cronologia (`undo` / `redo`).

### Lettura & Progetto
| Tool | Descrizione |
|---|---|
| `get_project` | Elenco media pool, timeline, cartelle, precisione (`standard`/`high`), file aperto e flag modifiche non salvate |
| `get_timeline` | Tracce (stato, clip, mixer audio, cross-transitions), marker e `revision` |
| `get_clip` | Dettaglio completo di una clip: trasformazioni, filtri, maschere, transizioni, keyframe |
| `get_markers` | Elenco marker di una timeline |
| `new_project`, `open_project`, `save_project` | Gestione progetto `.vvproj` |
| `import_media` | Importa file video/audio/immagini nel media pool e restituisce metadati e ID |
| `remove_media` | Rimuove un media dal pool e le relative clip |
| `import_otio`, `export_otio` | Importazione ed esportazione OpenTimelineIO (compatibile DaVinci Resolve) |
| `create_timeline`, `rename_timeline`, `duplicate_timeline` | Creazione, rinomina e duplicazione timeline |
| `create_folder`, `rename_folder`, `delete_folder`, `move_to_folder` | Organizzazione cartelle nel media pool |
| `set_processing_precision` | Imposta precisione di compositing: `standard` (8-bit) o `high` (16-bit float) |
| `undo`, `redo` | Annulla o ripete l'ultimo passo |

### Gestione Tracce & Mixer Audio
| Tool | Descrizione |
|---|---|
| `add_track` | Aggiunge una traccia `video` o `audio` |
| `remove_track` | Rimuove una traccia e le sue clip (non rimuove l'ultima del suo tipo) |
| `move_track` | **Riordina tracce video e audio** tramite `direction` (`up`/`down`/`top`/`bottom`) o `position` (1-based). Per il video cambia chi sta sopra in compositing |
| `set_track` | Imposta `muted`, `solo`, `locked` su una traccia |
| `set_track_mixer` | Regola `gain_db` (`-100..+30`) e `pan` (`-1..+1`) su `A1..` o `"master"` |
| `add_audio_effect`, `remove_audio_effect` | Aggiunge/rimuove effetti audio (`normalize`, `equalizer`, `multiband_compressor`, `mono`) su una traccia audio o `"master"` |

### Montaggio & Generatori
| Tool | Descrizione |
|---|---|
| `insert_clip` | Inserisce una porzione di media in timeline (video + tracce audio collegate) |
| `split` | Taglia una o più clip al frame indicato |
| `delete_clips`, `delete_ranges` | Elimina clip o intervalli `[start, end)` con opzione `ripple` e supporto `media_id` per tagliare pause/silenzi |
| `move_clips`, `trim_clip`, `slip_clip` | Spostamento, rifinitura bordi e slip interno del contenuto |
| `set_clip_speed` | Velocità costante (`speed`, `pitch_correction`, `fit`: `ripple`/`resize`/`keep_length`) e fermo immagine (`freeze_at` / `unfreeze`) |
| `link_clips`, `unlink_clips` | Collega o scollega clip in un gruppo |
| `make_compound_clip` | Raggruppa clip in una compound clip nidificata |
| `add_title`, `edit_title` | Crea o modifica un titolo testuale (testo, font, peso, corsivo, colore, dimensione, allineamento, posizione) |
| `add_solid_color`, `add_adjustment_clip` | Aggiunge clip colore solido o livello di regolazione |
| `set_clip_properties` | Imposta `opacity`, `position`, `scale`, `anchor`, `rotation`, `crop`, `flip_h`/`flip_v`, `blend_mode` (15 modalità), `gain_db`, `fade_in`/`fade_out`, `disabled`, `fill_color`, `matte` |
| `set_clip_color`, `set_clip_masks` | Colore etichetta clip e maschere (`rectangle`, `ellipse`, `path` con feather/inversione) |
| `add_marker`, `edit_marker`, `delete_marker` | Gestione marker sulla timeline |

### Filtri Video (inclusi BEN3, Chroma Key, Shadertoy e P5.js)
| Tool | Descrizione |
|---|---|
| `set_clip_filter` | Aggiunge o aggiorna uno qualsiasi dei **9 filtri video**: `chroma_key`, `background_removal`, `shadertoy`, `p5_canvas`, `color_correction`, `exposure`, `box_blur`, `gaussian_blur`, `drop_shadow` |
| `remove_clip_filter` | Rimuove uno specifico filtro (`kind`) o tutti i filtri dalla clip |

### Transizioni (Classiche, Smooth Cut & 20 Shadertoy GPU)
| Tool | Descrizione |
|---|---|
| `set_transition` | Transizione su bordo `start` o `end` di una clip: `push`, `cross_dissolve`, `smooth_cut`, `shadertoy` (+ `shadertoy_preset`), o `none` |
| `set_cross_transition` | Transizione a cavallo tra due clip adiacenti sulla stessa traccia (`left_clip_id`): supporta `push`, `cross_dissolve`, `smooth_cut` e tutti i **20 preset Shadertoy** |

**Elenco dei 20 preset `shadertoy_preset` disponibili:**
- *Livello 1 (Lineari/1D):* `linear_crossfade`, `linear_wipe`, `color_flash_fade`, `radial_clock_wipe`, `luma_matte_dissolve`
- *Livello 2 (Geometrici 2D):* `push_slide`, `iris_circle_open`, `zoom_scale_in_out`, `mosaic_pixelate`, `checkerboard_grid_wipe`
- *Livello 3 (Deformazioni & Rumore):* `wave_sine_displacement`, `swirl_twirl`, `chromatic_aberration_slide`, `page_curl`, `simplex_noise_burn`
- *Livello 4 (Multi-tap & Raymarching):* `directional_motion_blur_wipe`, `zoom_radial_blur`, `digital_glitch_spectral_drift`, `glass_prism_refraction`, `raymarched_heightfield_morphing`

### Keyframe & Audio Envelope Generator
| Tool | Descrizione |
|---|---|
| `set_keyframe`, `remove_keyframe` | Crea/aggiorna/rimuove keyframe con interpolazione (`hold`, `linear`, `ease_in`, `ease_out`, `ease_in_out`) su trasformazioni, opacità, gain e parametri filtro (`filter_param` 0..3 per Shadertoy, P5, BEN3 e Chroma Key) |
| `generate_audio_envelope` | Analizza il mix della timeline o uno stream audio via **RMS**, **bande FFT preset/personalizzabili (`custom_band_hz`)** o **rilevatore picchi dedicato (`peak_detector`)** e scrive automaticamente keyframe reattivi sul parametro scelto |

### Ispezione, Export & Finestra Editor
| Tool | Descrizione |
|---|---|
| `render_frame` | Restituisce un PNG esatto del frame richiesto (come in export) per verificare visivamente il risultato |
| `get_audio_levels` | Misura RMS e picchi in dBFS per finestre di frame (ideale per trovare silenzi e pause) |
| `export`, `export_status`, `cancel_export` | Avvia export MP4 (H.264 + AAC) in background, controlla avanzamento/FPS o annulla |
| `get_state`, `screenshot_ui`, `set_active_timeline`, `set_playhead` | *(Solo modalità `--attach`)* Legge selezione/playhead/timeline aperta, cattura screenshot della UI, cambia timeline o sposta il playhead |

---

## 5. Esempi pratici di interazione con un agente AI

Di seguito 4 scenari reali: per ciascuno trovi il **prompt in italiano** da dare all'agente e la **sequenza esatta di chiamate MCP** che l'agente eseguirà.

---

### Esempio 1: Montaggio semplice (import, tagli, rimozione pause, titolo, export)

**Prompt all'agente:**
> *"Importa `/Users/mario/Video/intervista.mp4`, crea una timeline con le stesse impostazioni del video, inserisci la clip dall'inizio, elimina tutte le pause più lunghe di mezzo secondo (sotto -45 dB) con ripple così audio e video restano sincronizzati, aggiungi un titolo in basso 'Mario Rossi — Demo' nei primi 4 secondi, fammi vedere il frame 50 per controllare e poi esporta in `/Users/mario/Video/intervista_montata.mp4`."*

**Sequenza di chiamate MCP dell'agente:**

1. Importa il file:
```json
// Tool: import_media
{ "paths": ["/Users/mario/Video/intervista.mp4"] }
```
2. Crea la timeline ereditando FPS e risoluzione dal media (es. `media_id: "1"`):
```json
// Tool: create_timeline
{ "name": "Intervista", "from_media": "1" }
```
3. Inserisce la clip al frame 0 (video su `V1` + audio collegato su `A1`):
```json
// Tool: insert_clip
{ "timeline_id": "1", "media_id": "1", "at": 0 }
```
4. Analizza i livelli audio per trovare i silenzi:
```json
// Tool: get_audio_levels
{ "media_id": "1", "start": 0, "end": 1500, "window": 1 }
```
5. Rimuove le pause trovate (es. frame `[120, 165]` e `[480, 530]`) in un solo passo con `ripple: true`:
```json
// Tool: delete_ranges
{
  "timeline_id": "1",
  "media_id": "1",
  "ranges": [[120, 165], [480, 530]],
  "ripple": true
}
```
6. Aggiunge una traccia video sopra (`V2`) e mette il titolo nei primi 100 frame (4s a 25fps):
```json
// Tool: add_track
{ "timeline_id": "1", "kind": "video" }

// Tool: add_title
{
  "timeline_id": "1",
  "text": "Mario Rossi — Demo",
  "at": 0,
  "duration": 100,
  "track": "V2",
  "size": 52,
  "color": [1.0, 1.0, 1.0, 1.0],
  "position": [0, -380]
}
```
7. Controlla visivamente il risultato al frame 50 e avvia l'export:
```json
// Tool: render_frame
{ "timeline_id": "1", "frame": 50, "max_width": 960 }

// Tool: export
{ "timeline_id": "1", "path": "/Users/mario/Video/intervista_montata.mp4" }
```

---

### Esempio 2: Transizioni classiche, Smooth Cut e Preset GPU Shadertoy

**Prompt all'agente:**
> *"Sulla timeline aperta, metti una transizione di ingresso `iris_circle_open` da 20 frame sulla prima clip (`"10"`), una cross-transition a effetto combustione (`simplex_noise_burn`) da 24 frame tra la clip `"10"` e la clip successiva, una cross-transition glitch (`digital_glitch_spectral_drift`) da 16 frame dopo la clip `"11"`, e uno `smooth_cut` dopo la clip `"12"`."*

**Chiamate MCP eseguite dall'agente:**

```json
// 1. Transizione di ingresso Shadertoy su clip "10"
// Tool: set_transition
{
  "timeline_id": "1",
  "clip_ids": ["10"],
  "edge": "start",
  "kind": "shadertoy",
  "shadertoy_preset": "iris_circle_open",
  "duration": 20,
  "ease": "in_out"
}

// 2. Cross-transition Simplex Noise Burn tra clip "10" e la clip subito a destra
// Tool: set_cross_transition
{
  "timeline_id": "1",
  "left_clip_id": "10",
  "kind": "shadertoy",
  "shadertoy_preset": "simplex_noise_burn",
  "duration": 24,
  "ease": "in_out"
}

// 3. Cross-transition Digital Glitch dopo clip "11"
// Tool: set_cross_transition
{
  "timeline_id": "1",
  "left_clip_id": "11",
  "kind": "shadertoy",
  "shadertoy_preset": "digital_glitch_spectral_drift",
  "duration": 16
}

// 4. Smooth Cut (optical flow) dopo clip "12"
// Tool: set_cross_transition
{
  "timeline_id": "1",
  "left_clip_id": "12",
  "kind": "smooth_cut",
  "duration": 10
}
```

---

### Esempio 3: Rimozione Sfondo AI (BEN3), Chroma Key e Riordino Tracce

**Prompt all'agente:**
> *"Ho il video del presentatore su V1 e uno sfondo animato su V2, ma sono invertiti! Porta la traccia dello sfondo sotto il presentatore, poi applica al presentatore `background_removal` (BEN3) con sfondo verde e subito dopo un `chroma_key` verde con riduzione spill a 0.65 e leggero choke 0.1 per scontornarlo pulito sopra lo sfondo. Controlla il frame 60."*

*(Nota: puoi anche usare direttamente `bg_mode: "transparent"` in `background_removal`, oppure `chroma_key` da solo su riprese green-screen reali!)*

**Chiamate MCP eseguite dall'agente:**

```json
// 1. Riordina le tracce: porta V1 (presentatore) sopra V2 (sfondo)
// Tool: move_track
{
  "timeline_id": "1",
  "track": "V1",
  "direction": "up"
}

// 2. Applica Rimozione Sfondo AI (BEN3) al presentatore (clip "5")
// Tool: set_clip_filter
{
  "timeline_id": "1",
  "clip_ids": ["5"],
  "kind": "background_removal",
  "enabled": true,
  "threshold": 0.5,
  "softness": 0.12,
  "feather": 1.5,
  "bg_mode": "solid_color",
  "bg_color": [0.0, 1.0, 0.0, 1.0]
}

// 3. Applica Chroma Key GPU per rendere il verde trasparente e rimuovere lo spill
// Tool: set_clip_filter
{
  "timeline_id": "1",
  "clip_ids": ["5"],
  "kind": "chroma_key",
  "enabled": true,
  "key_color": [0.0, 1.0, 0.0, 1.0],
  "similarity": 0.35,
  "smoothness": 0.10,
  "spill": 0.65,
  "choke": 0.10,
  "invert": false
}

// 4. Verifica visiva del compositing tra V2 (presentatore scontornato) e V1 (sfondo)
// Tool: render_frame
{ "timeline_id": "1", "frame": 60, "max_width": 960 }
```

---

### Esempio 4: Effetti creativi (Shadertoy, P5.js) + Audio Envelope FFT/Picchi + Mixer Audio

**Prompt all'agente:**
> *"Sulla clip video `"20"` applica l'effetto `p5_canvas` con preset `ascii_color` in modalità `screen` e aggiungi una `drop_shadow`. Poi genera keyframe audio-reattivi dai bassi della musica (60–180 Hz) con il rilevatore picchi attivo per far pulsare la scala X e Y della clip tra 1.0 e 1.15 a ogni colpo di cassa, e controlla anche `param0` del P5 con l'inviluppo RMS. Infine metti un equalizzatore sul canale Master e abbassa la traccia audio A1 di -3 dB."*

**Chiamate MCP eseguite dall'agente:**

```json
// 1. Aggiunge P5.js ASCII Color in blend Screen
// Tool: set_clip_filter
{
  "timeline_id": "1",
  "clip_ids": ["20"],
  "kind": "p5_canvas",
  "p5_preset": "ascii_color",
  "p5_blend_mode": "screen",
  "params": [0.4, 0.7, 0.8, 0.5]
}

// 2. Aggiunge un effetto Shadertoy (es. CRT Scanlines) oppure Drop Shadow
// Tool: set_clip_filter
{
  "timeline_id": "1",
  "clip_ids": ["20"],
  "kind": "shadertoy",
  "shadertoy_preset": "crt_scanlines",
  "speed": 1.0
}

// 3. Genera keyframe di battito (rilevatore picchi su banda FFT 60-180 Hz) su Scale X e Scale Y
// Tool: generate_audio_envelope
{
  "timeline_id": "1",
  "clip_id": "20",
  "param": "scale_x",
  "custom_band_hz": [60.0, 180.0],
  "peak_detector": true,
  "peak_threshold": 0.55,
  "peak_min_distance": 6,
  "peak_decay_frames": 4,
  "min_out": 1.0,
  "max_out": 1.15
}

// Tool: generate_audio_envelope
{
  "timeline_id": "1",
  "clip_id": "20",
  "param": "scale_y",
  "custom_band_hz": [60.0, 180.0],
  "peak_detector": true,
  "peak_threshold": 0.55,
  "peak_min_distance": 6,
  "peak_decay_frames": 4,
  "min_out": 1.0,
  "max_out": 1.15
}

// 4. Anima param0 del filtro P5.js con l'inviluppo RMS continuo
// Tool: generate_audio_envelope
{
  "timeline_id": "1",
  "clip_id": "20",
  "param": "filter_param",
  "filter_kind": "p5_canvas",
  "param_index": 0,
  "band_preset": "rms",
  "attack_ms": 15,
  "release_ms": 80,
  "min_out": 0.2,
  "max_out": 0.9
}

// 5. Regola il mixer audio A1 e aggiunge un Equalizzatore sul Master
// Tool: set_track_mixer
{ "timeline_id": "1", "channel": "A1", "gain_db": -3.0 }

// Tool: add_audio_effect
{ "timeline_id": "1", "channel": "master", "kind": "equalizer" }

// 6. Imposta un fade-out manuale con keyframe di opacità alla fine della clip
// Tool: set_keyframe
{
  "timeline_id": "1",
  "clip_id": "20",
  "param": "opacity",
  "timeline_frame": 220,
  "value": 100.0,
  "interpolation": "ease_in_out"
}

// Tool: set_keyframe
{
  "timeline_id": "1",
  "clip_id": "20",
  "param": "opacity",
  "timeline_frame": 250,
  "value": 0.0,
  "interpolation": "ease_in_out"
}
```

---

## 6. Consigli pratici per lavorare al meglio con l'agente

1. **Chiedi sempre verifiche visive con `render_frame`**: dopo aver applicato Chroma Key, BEN3, Shadertoy, P5.js o titoli, l'agente può "vedere" il frame renderizzato in PNG e rifinire parametri come `similarity`, `spill`, `threshold` o posizione del testo.
2. **Usa la modalità `--attach` per montaggio collaborativo**: puoi selezionare una clip nella timeline di Venturi e chiedere all'agente *"applica una dissolvenza con effetto vetro sulla clip selezionata"* — l'agente chiama `get_state` per leggere esattamente cosa stai guardando e quale clip hai selezionato.
3. **Rallenty, fermo immagine e precisione 16-bit**: chiedi `set_clip_speed` (es. `speed: 0.5` con `pitch_correction: true`) e `set_processing_precision("high")` prima di color correction pesanti o shader complessi.
4. **Esporta la timeline verso altri NLE**: con `export_otio` puoi esportare il montato in formato `.otio` per aprirlo su DaVinci Resolve.
5. **Tutto è reversibile**: se un esperimento non ti convince, basta `Cmd+Z` / `Ctrl+Z` in Venturi oppure chiedere all'agente *"fai undo"*.
