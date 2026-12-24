# lcvgc (Live CV Gate Coder) DSL Specification


<!-- vim-markdown-toc GFM -->

* [Overview](#overview)
* [Startup Options](#startup-options)
* [1. Device Definition (device)](#1-device-definition-device)
    * [1.1 Listing Available MIDI Ports (list_ports)](#11-listing-available-midi-ports-list_ports)
    * [1.2 Multi-Device MIDI Routing](#12-multi-device-midi-routing)
* [2. Instrument Definition (instrument)](#2-instrument-definition-instrument)
    * [Default Gate Ratio Values](#default-gate-ratio-values)
    * [Default Velocity Values](#default-velocity-values)
* [3. Kit Definition (kit)](#3-kit-definition-kit)
* [4. Tempo (tempo)](#4-tempo-tempo)
* [4.1 Scale (scale)](#41-scale-scale)
* [5. File Splitting (include)](#5-file-splitting-include)
* [6. Variables (var)](#6-variables-var)
    * [6.1 Scope](#61-scope)
    * [6.2 Redefinition via eval](#62-redefinition-via-eval)
    * [6.3 Relationship with include](#63-relationship-with-include)
    * [6.4 Reserved Words](#64-reserved-words)
* [7. Clip Definition (clip)](#7-clip-definition-clip)
    * [7.1 bars Option](#71-bars-option)
    * [7.2 Time Signature (time)](#72-time-signature-time)
    * [7.3 Scale Specification (scale)](#73-scale-specification-scale)
    * [7.4 Octave Shift (`[>>]` / `[<<]`)](#74-octave-shift---)
    * [7.5 Pitched Instrument Notation](#75-pitched-instrument-notation)
        * [Parse Rules](#parse-rules)
    * [7.6 Shorthand Notation](#76-shorthand-notation)
        * [Single Note Shorthand](#single-note-shorthand)
        * [Chord Name Shorthand](#chord-name-shorthand)
        * [Mixing Single Notes and Chord Names](#mixing-single-notes-and-chord-names)
        * [Shorthand Within Chords](#shorthand-within-chords)
    * [7.7 Repetition](#77-repetition)
    * [7.8 Articulation (Gate Control)](#78-articulation-gate-control)
        * [Normal](#normal)
        * [Staccato `'`](#staccato-)
        * [Direct Gate Ratio Specification `gN`](#direct-gate-ratio-specification-gn)
        * [Combinations](#combinations)
        * [Notation Summary](#notation-summary)
        * [Gate Duration Calculation](#gate-duration-calculation)
        * [Retrigger Guarantee](#retrigger-guarantee)
        * [Minimum Gate Off Duration](#minimum-gate-off-duration)
    * [7.9 Multi-line Notation](#79-multi-line-notation)
    * [7.10 Bar Jump (`>N`)](#710-bar-jump-n)
    * [7.11 `|` Beat Boundary Snap (Pitched Instruments)](#711--beat-boundary-snap-pitched-instruments)
    * [7.12 Chords (Bracket Notation)](#712-chords-bracket-notation)
    * [7.13 Chord Name Notation](#713-chord-name-notation)
    * [7.14 Arpeggio](#714-arpeggio)
    * [7.15 Drums (Step Sequencer Notation)](#715-drums-step-sequencer-notation)
        * [Hit Symbols](#hit-symbols)
        * [`|` Beat Boundary Snap](#-beat-boundary-snap)
        * [`>N` Bar Jump](#n-bar-jump)
        * [Repetition](#repetition)
        * [Probability Row](#probability-row)
    * [7.16 CC Automation](#716-cc-automation)
        * [Step Mode](#step-mode)
        * [Time-based Mode](#time-based-mode)
        * [Exponential Curve Interpolation](#exponential-curve-interpolation)
        * [Mixing Both Modes](#mixing-both-modes)
* [8. Scene Definition (scene)](#8-scene-definition-scene)
    * [8.1 Probability](#81-probability)
    * [8.2 Shuffle](#82-shuffle)
    * [8.3 Weighted Shuffle](#83-weighted-shuffle)
    * [8.4 Tempo Changes](#84-tempo-changes)
    * [8.5 Combinations](#85-combinations)
* [9. Session Definition (session)](#9-session-definition-session)
* [10. Playback Control](#10-playback-control)
    * [10.1 Scene Playback](#101-scene-playback)
    * [10.2 Session Playback](#102-session-playback)
    * [10.3 Stop](#103-stop)
    * [10.3.1 Pause and Resume (pause / resume)](#1031-pause-and-resume-pause--resume)
    * [10.3.2 Muting and Unmuting Clips (mute / unmute)](#1032-muting-and-unmuting-clips-mute--unmute)
    * [10.4 Playback Control Semantics (stop / pause / mute)](#104-playback-control-semantics-stop--pause--mute)
    * [10.5 MIDI Transport Message Emission (Start / Stop)](#105-midi-transport-message-emission-start--stop)
* [11. Error Handling](#11-error-handling)
    * [11.1 eval Failure](#111-eval-failure)
    * [11.2 Undefined References](#112-undefined-references)
    * [11.3 Deletion Operations](#113-deletion-operations)
    * [11.4 Internal Engine Panics](#114-internal-engine-panics)
    * [11.5 MIDI Output Errors](#115-midi-output-errors)
    * [11.6 Neovim Disconnection](#116-neovim-disconnection)
* [12. Grammar Rules Summary](#12-grammar-rules-summary)

<!-- vim-markdown-toc -->

## Overview

lcvgc is a live coding engine that describes MIDI sequences in a text-based DSL and evaluates/plays them in real time. By selecting and evaluating (eval) arbitrary blocks from an editor, you can modify the playing music in real time.

It supports sequences for everything from modular synths (CV/Gate) to MIDI synths in general.

The file extension is `.cvg`.

The daemon also generates a grammar tutorial covering the main syntax of this spec (the `tutorial` request, [lsp-in-out.md](lsp-in-out.md) section 4.13). The tutorial is built from the syntax docs (descriptions and examples) owned by each parser, and every example is verified by tests to parse.

---

## Startup Options

```
lcvgc [OPTIONS]

OPTIONS:
  --file <path>          DSL file (.cvg) to load on startup
  --port <N>             LSP server listen port. Default: 5555
  --midi-device <name>   MIDI output device name. Omit for system default
  --log-level <level>    Log level (error, warn, info, debug). Default: info
  --config <path>        Config file path. Default: ~/.config/lcvgc/config.toml
  --watch <path>         Watch the given path for file changes and re-evaluate automatically (hot reload)
  -V, --version          Show version
  -h, --help             Show help
```

**Examples:**

```bash
# Start with default settings
$ lcvgc

# Load a file on startup
$ lcvgc --file my_song.cvg

# Specify port and MIDI device
$ lcvgc --port 7777 --midi-device "IAC Driver Bus 1"

# Start with debug logging
$ lcvgc --file live.cvg --log-level debug
```

When `--file` is specified, all blocks in the file are automatically eval'd on startup. This is useful for setting up an initial state without using `:LcvgcEval` from Neovim.

---

## 1. Device Definition (device)

Assigns a name to a MIDI port. The port name specifies the name recognized as a MIDI device by the OS, written without quotes. The `port` value is read up to the next newline or the closing `}`.

```
device mutant_brain {
  port Mutant Brain
}

device volca_keys {
  port volca keys
}
```

A `device` block accepts the following options:

| Key | Type | Default | Description |
|------|-----|--------|------|
| `port` | unquoted string (until newline / `}`) | (required) | OS-level MIDI output port name |
| `transport` | `true` or `false` | `true` | Whether to emit MIDI System Real-Time messages (Start/Stop) to this device on `play` / `stop` (see §10.5) |

`port` and `transport` may appear in any order, each at most once.

The `port` value is taken verbatim up to the end of the line or `}`, so a trailing `//` comment on a `port` line becomes part of the port name. Put comments on a separate line.

```
device mb {
  port Mutant Brain
  transport true        // optional; this is the default
}

device monitor_synth {
  port USB MIDI
  transport false       // do not send Start/Stop to this device
}
```

### 1.1 Listing Available MIDI Ports (list_ports)

The port name specified in a `device`'s `port` field must match a name recognized as a MIDI device by the OS. You can retrieve a list of available MIDI ports by sending the `list_ports` command via the engine's JSON protocol.

**Request:**

```json
{"type": "list_ports"}
```

**Response:**

```json
{
  "success": true,
  "ports": [
    {"name": "Mutant Brain:Mutant Brain MIDI 1 28:0", "direction": "out"},
    {"name": "volca keys:volca keys MIDI 1 24:0", "direction": "out"},
    {"name": "Mutant Brain:Mutant Brain MIDI 1 28:0", "direction": "in"},
    {"name": "nanoKONTROL2:nanoKONTROL2 MIDI 1 32:0", "direction": "in"}
  ]
}
```

| Field | Type | Description |
|-------|------|-------------|
| `name` | string | OS MIDI port name. Can be used directly in a `device`'s `port` field |
| `direction` | string | `"out"` = MIDI output port, `"in"` = MIDI input port |

The Neovim plugin sends `list_ports` to the engine when completing the `port` field inside a `device` block, and presents the returned port names as completion candidates. This works even when the engine and editor run on different hosts (e.g., editor on WSL2, engine on Windows Native), since the port list comes from the engine's actual MIDI environment. Use port names with `direction: "out"` for the `device`'s `port` field.

### 1.2 Multi-Device MIDI Routing

The logical device name referenced by `instrument.device` and `kit.device` acts as the lookup key for the MIDI sink a given event is dispatched to. At startup the engine reads every `device` block in the loaded DSL and builds a `device name -> MIDI output port connection` map (`PortManager` + `MidirSink`).

During playback every MIDI event generated from a clip carries the `device` of the clip's instrument (or kit) **baked in at compile time**; the `PlaybackDriver` uses that value to select the target sink.

#### Routing rules

- **One clip targets one device per line**: every event from a single pitched line (or drum row) flows to the `device` of its referenced instrument (or kit). When multiple lines coexist in one clip, each line is routed independently.
- **Per-device `AllNotesOff`**: `CC#123 value=0` messages emitted by `stop` / `mute` / `pause` are queued as `(device, channel)` pairs and delivered only to the sink of the named device. Other devices are not touched.
- **Events for unknown devices**: events whose `device` has no entry in the sink map (connection failure at startup, or an unregistered name) are logged at `warn` and dropped; the engine keeps running.
- **Partial connection success**: if one device fails to connect, routing to the remaining healthy devices continues unaffected.
- **Backward-compatible `default` sink**: a connection given via the CLI option `--midi-device <port>` is registered under the logical name `"default"`. Events whose compile-time `device` is the empty string fall back to `"default"`.

#### Startup sink map construction

1. After loading the DSL, fetch the list of `DeviceDef` entries from the evaluator's `Registry`.
2. For each entry, call `PortManager::connect(name, port)` using the logical `name`.
3. On success, register `MidirSink::new(pm, name)` under that name in the sink map.
4. On failure, log at `warn` and skip that device (others continue).
5. If `--midi-device` is given, additionally attempt a `"default"` connection.
6. If the sink map is non-empty, spawn `run_driver(evaluator, sinks, clock)` on a tokio task.

---

## 2. Instrument Definition (instrument)

Assigns a name to a device + MIDI channel combination. Drum-type instruments specify a fixed note. The gate ratio controls the Note On to Note Off duration. CC mappings allow aliases for control change numbers.

```
instrument bass {
  device mutant_brain
  channel 1
  gate_normal 80           // Normal gate ratio (%). Default if omitted: 80
  gate_staccato 40         // Staccato gate ratio (%). Default if omitted: 40
  velocity_normal 100      // Normal velocity (0-127). Default for notes without a `vN` suffix. Default if omitted: 100
  velocity_accent 127      // Accent velocity (0-127). Default for the `X` drum hit. Default if omitted: 127
  velocity_ghost 40        // Ghost velocity (0-127). Default for the `o` drum hit. Default if omitted: 40
  cc cutoff 74             // Assign alias "cutoff" to CC#74
  cc resonance 71          // CC#71
}

instrument lead {
  device mutant_brain
  channel 2
  gate_normal 75
  gate_staccato 30
  cc cutoff 74
  cc vibrato 1
}

instrument pad {
  device mutant_brain
  channel 3
  gate_normal 100          // 100 = legato (no Gate Off)
  gate_staccato 60
  cc pan 10
}

instrument keys {
  device mutant_brain
  channel 3
}
// gate_normal, gate_staccato omitted → default values apply

// Drum-type: has a fixed note
instrument bd {
  device mutant_brain
  channel 10
  note c2
  gate_normal 50           // Gate control is available for drums too
  gate_staccato 20
}

// Modular synth algorithm switching, etc.
instrument mod_osc {
  device mutant_brain
  channel 4
  cc algorithm 12          // Module-specific CC number
  cc waveform 14
}
```

### Default Gate Ratio Values

| Parameter | Default Value |
|-----------|---------------|
| `gate_normal` | 80 |
| `gate_staccato` | 40 |

### Default Velocity Values

`velocity_normal` / `velocity_accent` / `velocity_ghost` can override the default velocity values (all optional, and variable references are also allowed).

| Parameter | Default Value | Scope |
|-----------|---------------|-------|
| `velocity_normal` | 100 | Pitched instruments: default velocity for notes without a `vN` suffix. Drums: default velocity for `x` (normal hit) |
| `velocity_accent` | 127 | Drums: default velocity for `X` (accent hit) |
| `velocity_ghost` | 40 | Drums: default velocity for `o` (ghost hit) |

- For pitched instruments, appending `vN` to a note (e.g. `c4v80`) takes precedence over `velocity_normal`.
- `velocity_accent` / `velocity_ghost` are primarily for overriding the default velocity of the `X` / `o` hits in drum kits. Since pitched-instrument note notation has no symbols for accent / ghost, they are not used directly for pitched instruments.

---

## 3. Kit Definition (kit)

Defines drum-type instruments as a group. The device is specified at the kit level. Each instrument can have `gate_normal`, `gate_staccato`, `velocity_normal`, `velocity_accent`, and `velocity_ghost` specified (defaults apply if omitted). `velocity_normal` / `velocity_accent` / `velocity_ghost` override the default velocity of the `x` / `X` / `o` hits respectively.

```
kit tr808 {
  device mutant_brain
  bd    { channel 10, note c2, gate_normal 50, gate_staccato 20 }
  snare { channel 10, note d2, velocity_accent 120, velocity_ghost 30 }
  hh    { channel 10, note f#2, gate_normal 30, gate_staccato 10 }
  oh    { channel 10, note a#2, gate_normal 80 }
  clap  { channel 10, note d#2 }
}
```

---

## 4. Tempo (tempo)

Set globally. Can be eval'd independently.

```
// Set with a literal value
tempo 120

// Change immediately (just eval it)
tempo 140
```

Tempo changes can be specified within a scene.

```
// +5 BPM per loop
scene buildup {
  drums_a
  bass_a
  tempo +5
}

// Reset to a fixed value with a literal
scene drop {
  drums_a
  bass_a
  tempo 120
}
```

A `tempo` entry inside a scene is **evaluated and applied to the clock each time the scene completes one loop**. `tempo +5` accumulates; `tempo 120` re-sets to 120 every loop (idempotent). The entry is **not** applied on the initial scene activation — the very first loop boundary is the first apply. When a session transitions to a different scene, the boundary is treated as "the previous scene just finished a loop", so the previous scene's tempo entry applies at that transition.

The sign of `tempo +N` / `tempo -N` may be separated from the number by **any amount of in-line whitespace (spaces / tabs)**; newlines are not permitted. `tempo +5`, `tempo + 5`, and `tempo +  \t  5` are all equivalent.

---

## 4.1 Scale (scale)

Set globally. Can be eval'd independently. Can be overridden with `[scale ...]` in a clip. The scale specification does not affect playback behavior; it serves as hint information for LSP completion.

The syntax is `scale <root>_<scale type>`: the root note and the scale type are joined with `_` into a single word (the space-separated form `scale c minor` is a syntax error). A sharp root can be written as either `c#` or `cs` (see Section 7.5).

```
// Set globally
scale c_minor

// Change immediately (just eval it)
scale d_dorian

// Sharp root (both lines mean the same)
scale cs_minor
scale c#_minor
```

To override at the clip level:

```
scale c_minor

clip bass_a [bars 1] {
  // The global scale (c_minor) applies
  bass c:3:8 eb f::4 g::2
}

clip lead_a [bars 1] [scale d_dorian] {
  // Overridden at the clip level → d_dorian applies
  lead d:3:4 e f g
}
```

If `[scale ...]` is not specified on a clip, the global scale applies. If the global scale is also unset, the LSP provides only generic note name and chord name (every root × every suffix) completions.

---

## 5. File Splitting (include)

Loads another `.cvg` file by relative path. **Includes are only allowed at the top of the file** (similar to C's `#include`). An include appearing after a non-include block will result in an error. Circular includes result in a parse error. If the same file is included more than once, subsequent includes are silently skipped (the engine tracks loaded paths).

```
include ./setup.cvg
include ./clips/drums.cvg
include ./clips/bass.cvg
```

```
// setup.cvg
var dev = mutant_brain

// drums.cvg
include ./setup.cvg       // First time: loaded

// song.cvg
include ./setup.cvg       // Loaded
include ./drums.cvg       // The include setup.cvg inside drums.cvg is skipped
```

File path completion is provided by the editor plugin (lcvgc.nvim). The engine may run in a different environment from the editor, so it does not return path candidates.

---

## 6. Variables (var)

Define variables with `var name = value`. Reference them by writing the name directly without `$`. The parser first looks for an identifier at the value position as a variable in the current scope; if found, it is expanded; if not, it is treated as a literal.

```
// Global variables
var dev = mutant_brain
var default_gate = 80
var bass_ch = 1
var cutoff_cc = 74

instrument bass {
  device dev                    // Variable dev → mutant_brain
  channel bass_ch               // Variable bass_ch → 1
  gate_normal default_gate      // Variable default_gate → 80
  cc cutoff cutoff_cc           // Variable cutoff_cc → 74
}

instrument lead {
  device mutant_brain           // Writing directly without a variable is also fine
  channel 2
}
```

### 6.1 Scope

Two-level scope: global (top-level) and block (inside `{}`). The inner scope takes priority (shadowing).

```
var ch = 1

instrument bass {
  var ch = 3                    // Different value inside the block
  device mutant_brain
  channel ch                    // → 3
}

instrument lead {
  device mutant_brain
  channel ch                    // → 1 (global)
}
```

### 6.2 Redefinition via eval

Re-evaluating a global variable changes its value. However, blocks that have already been eval'd are not affected (the change takes effect the next time that block is eval'd).

```
var dev = mutant_brain
// eval bass → uses mutant_brain

var dev = keystep
// re-eval bass → uses keystep
```

### 6.3 Relationship with include

Global variables from included files are merged into the caller. When names conflict, the one eval'd later wins.

```
// config.cvg
var dev = mutant_brain
var default_gate = 80
```

```
// song.cvg
include ./config.cvg          // dev, default_gate become available
var default_gate = 90           // Override

instrument bass {
  device dev                    // → mutant_brain
  channel 1
  gate_normal default_gate      // → 90 (overridden value)
}
```

### 6.4 Reserved Words

The following keywords cannot be used as variable names:

`device`, `instrument`, `kit`, `clip`, `scene`, `session`, `include`, `tempo`, `play`, `stop`, `pause`, `resume`, `mute`, `unmute`, `var`, `port`, `transport`, `channel`, `note`, `gate_normal`, `gate_staccato`, `velocity_normal`, `velocity_accent`, `velocity_ghost`, `cc`, `use`, `resolution`, `arp`, `bars`, `time`, `scale`, `repeat`, `loop`

---

## 7. Clip Definition (clip)

The unit of a playback pattern. Eval'ing a clip with the same name overwrites it, and clips used by a currently playing scene switch to the new content on the next **4-bar grid boundary** measured from the transport start (every staged replacement commits together on the same grid downbeat). This bounds the swap latency to at most 4 bars even for long clips, and the new clip starts playing from its own bar head (tick 0). The grid is a fixed 4/4-only value for now; odd-meter support is future work.

This **4-bar grid** is counted not by the score-relative bar position but by the **number of bars actually played since the transport start (the song head = play start)** — the boundary is the cumulative tick `transport_tick` divided by `4 × ticks-per-bar`. It is not reset by scene transitions or by repeats of a session `[loop]` entry; it is marked consistently every 4 bars from the song head. Even when the scene switches during session playback, it stays on the same grid.

### 7.1 bars Option

```
// bars specified: fit to N bars
// If too short, pad the end with rests
// If overflow, truncate to N bars worth of length (warning displayed, not an error)
clip bass_a [bars 1] {
  bass c:3:8 c:3:8 eb:3:8 f:3:4 g:3:2
}

// bars omitted: loop based on the total duration of notes in the clip
// Playing clips of different lengths simultaneously creates polyrhythms
clip bass_poly {
  bass c:3:4 eb:3:4 f:3:4
}
```

### 7.2 Time Signature (time)

A time signature can be specified per clip. Default if omitted is 4/4.

```
// 3/4 time
clip waltz_bass [bars 2] [time 3/4] {
  bass c:3:4 e g
  bass f:3:4 a c
}

// 4/4 (default, can be omitted)
clip drums_a [bars 1] {
  use tr808
  resolution 16
  // 16 steps = 4 beats
  bd x|x|x|x
}

// 3/4 drums
clip drums_waltz [bars 1] [time 3/4] {
  use tr808
  resolution 16
  // 12 steps = 3 beats
  bd x|x|x
}
```

### 7.3 Scale Specification (scale)

Specifying a scale on a clip causes the LSP to offer diatonic chords and progression candidates for that scale in completions. The scale specification does not affect playback behavior; it serves as hint information for LSP completion.

```
// Scale specification
clip chords_a [bars 4] [scale c_minor] {
  keys cm7:4:2       // LSP suggests next chord candidates:
                     //   fm7 (IVm7), gm7 (Vm7), g7 (V7),
                     //   ebM7 (bIII), abM7 (bVI), bb7 (bVII), dm7b5 (IIm7b5)
  keys fm7:3:2
  keys g7:3:2
  keys cm7:4:1
}

// Major scale
clip chords_b [bars 4] [scale g_major] {
  keys gM7:4:2       // I → candidates: am7(II), bm7(III), cM7(IV), d7(V), em7(VI)
  keys cM7:4:2
  keys d7:3:2
  keys gM7:4:1
}

// Modes can also be specified
clip chords_c [bars 4] [scale d_dorian] {
  keys dm7:4:2
  keys g7:3:2
  keys em7:3:2
  keys dm7:4:1
}
```

LSP completion behavior:

- After `scale ` / `[scale ` → every combination of the 17 root notes × 9 scale types: `c_major`, `c_minor`, ... `cs_major`, ... `b_locrian`
  - Typing a root note narrows the candidates to that root (e.g. `cs` → `cs_major`, `cs_minor`, ...)
  - Sharps are offered in the `cs` form (the `c#` form is not offered), so that narrowing works even when the editor's word characters do not include `#`
- After the instrument name inside a clip (where notes and chords are written) → candidates in this order
  1. When a scale is resolved: the 7 notes of that scale
  2. When a scale is resolved: the 7 diatonic chords of that scale (major chords carry `M`, as in `cM`, because without it the token is a single note)
  3. When no scale is resolved: the 17 single notes (`c`, `cs`, `db`, ...)
  4. Always: 17 roots × every chord suffix spelling (24 spellings including aliases) = 408 candidates (e.g. `csus4`, `cdim`, `cadd9`, `csm7`, `cMaj7`). Chords already offered as diatonic chords are not repeated
  - Sharps are offered in the `cs` form. Typing `cs` leaves the C# chords (`csm7`, `csM7`, ...) plus `csus2` / `csus4` (C sus); typing `css` leaves only `cssus2` / `cssus4`
  - `csus4` is read as C sus4, and `cssus4` as C# sus4
- When there is a preceding chord → next chord candidates based on the progression table (with degree information)

Supported scale types:

| Scale | Diatonic Chord Examples (key=c) |
|-------|------|
| major | cM7, dm7, em7, fM7, g7, am7, bm7b5 |
| minor (natural) | cm7, dm7b5, ebM7, fm7, gm7, abM7, bb7 |
| harmonic_minor | cmM7, dm7b5, ebM7#5, fm7, g7, abM7, bdim7 |
| melodic_minor | cmM7, dm7, ebM7#5, f7, g7, am7b5, bm7b5 |
| dorian | cm7, dm7, ebM7, f7, gm7, am7b5, bbM7 |
| mixolydian | c7, dm7, em7b5, fM7, gm7, am7, bbM7 |

The `[scale ...]` on a clip is optional. If omitted, the global `scale` setting (see Section 4.1) applies. If the global scale is also unset, the LSP provides only generic note name and chord name (every root × every suffix) completions.

### 7.4 Octave Shift (`[>>]` / `[<<]`)

Writing `[>>]` / `[<<]` in a clip's option position transposes the whole clip's pitch up or down in octave (12-semitone) steps.

```
// Transpose the whole clip +1 octave
clip lead_up [>>] {
  lead c:4:4 e g    // actually sounds as C5, E5, G5
}

// Transpose the whole clip -1 octave
clip bass_down [<<] {
  bass c:3:4 e g    // actually sounds as C2, E2, G2
}

// Multiple [>>] / [<<] tokens accumulate
clip lead_up2 [>> >>] {  // +2 octaves
  lead c:4:4
}

clip net_up [>> >> <<] {  // +1 octave (accumulated result)
  lead c:4:4
}
```

Specification:

- `[>>]` is +1 octave, `[<<]` is -1 octave.
- Multiple `>>` / `<<` tokens separated by whitespace inside the bracket **accumulate** (`[>> >>]` is +2, `[>> <<]` is 0).
- Specifying multiple separate brackets such as `[>>] [>>]` also accumulates.
- The LSP offers `>>` / `<<` after `[`. Because they can be repeated, they stay in the candidates even when already used, unlike `bars` and the others.
- It can be combined with `[bars ...]` / `[time ...]` / `[scale ...]` in any order.
- The shift applies **only to pitched clips**. It has no effect on drum clips.
- If a shifted MIDI note number falls outside the range (0-127), it is a **compile error**.
- The shift applies uniformly to both explicit octave specifications (e.g. `c:3`) inside the clip and to the carried-over octave used when omitted.

### 7.5 Pitched Instrument Notation

Format: `instrument_name note_or_chord_name[:octave][:duration] ...`

Both single notes and chord names use a unified 3-section format with `:` separators.

```
clip bass_a [bars 1] {
  // Full notation (3 sections)
  bass c:3:8 c:3:8 eb:3:8 f:3:4 g:3:2

  // Shorthand: octave and duration carry over from the previous value
  // Defaults at the start of a clip are o4, :4
  bass c:3:8 c f::4 g::2
  //   c:3:8 → o3, :8 are set
  //   c     → carries over o3, :8
  //   f::4  → carries over o3, changes only duration to :4 (:: omits octave)
  //   g::2  → carries over o3, changes only duration to :2
}

clip lead_a [bars 1] {
  lead eb:5:4 d::8 c bb:4:2
  //   eb:5:4 → o5, :4
  //   d::8   → carries over o5, changes to :8
  //   c      → o5, :8
  //   bb:4:2 → o4, :2
}
```

- Note names: `c c# db d d# eb e f f# gb g g# ab a a# bb b` (all lowercase)
  - Sharps can also be written in the `s` form: `cs`=`c#`, `ds`=`d#`, `fs`=`f#`, `gs`=`g#`, `as`=`a#` (e.g. `cs:3:8`, `csm7`)
  - When `sus` directly follows a natural note, as in `csus4`, it is read as "natural + sus" (C sus4). Write C# sus chords as `cssus4` / `c#sus4`
- Chord names: `cm7`, `fM7`, `g7`, etc. (see Section 7.13 for the suffix list)
- Octave: `0-9` — specified with `:` separator. Omission carries over the previous value
- Duration: `1`=whole note, `2`=half note, `4`=quarter, `8`=eighth, `16`=sixteenth; dotted notes append `.` like `4.` or `8.`. Omission carries over the previous value. It must be an integer of 1 or more; `0` is a syntax error
- Rest: `r[:duration]` (duration carries over if omitted; `r:0` is a syntax error)
- Staccato: append `'` to the end of a note → `gate_staccato` is applied
- Direct gate specification: append `gN` to the end of a note → plays with gate ratio N%

#### Parse Rules

Common parse rules for both single notes and chord names.

| Notation | Octave | Duration | Description |
|----------|--------|----------|-------------|
| `c` / `cm7` | carry over | carry over | Both omitted |
| `c:3` / `cm7:4` | 3 / 4 | carry over | Octave only specified |
| `c:3:8` / `cm7:4:2` | 3 / 4 | eighth / half | Full notation |
| `c::8` / `cm7::2` | carry over | eighth / half | Octave omitted, duration only changed |

### 7.6 Shorthand Notation

Octave and duration carry over from the previous value. Defaults at the start of a clip are o4, :4. This carry-over is maintained across lines.

#### Single Note Shorthand

```
clip bass_a [bars 2] {
  bass c:3:8 c f::4 g::2
  //   c:3:8 → o3, :8
  //   c     → o3, :8 (both carried over)
  //   f::4  → carries over o3, changes to :4 (:: omits octave)
  //   g::2  → carries over o3, changes to :2

  // The second line also carries over the state from the end of the previous line (o3, :2)
  bass ab::8 g eb::4 c::2
}
```

#### Chord Name Shorthand

The parse rules are the same for chord names. `::` for octave omission + duration change works the same way.

```
clip chords_a [bars 4] {
  keys cm7:4:2       // o4, :2
  keys fm7::1        // carries over o4, changes to :1 (:: omits octave)
  keys g7            // o4, :1 both carried over
  keys cm7:3:4       // changes to o3, changes to :4
}
```

#### Mixing Single Notes and Chord Names

Even when mixing single notes and chord names within the same clip, octave and duration carry over consistently.

```
clip mixed_a [bars 2] {
  keys cm7:4:2                   // o4, :2
  keys [f:3 a c eb]:2            // o3 (explicit), :2
  keys bbM7::1                   // carries over o3, :1 (:: omits octave)
}
```

#### Shorthand Within Chords

Within chords (bracket notation), the first note's octave becomes the reference, and subsequent ones can be omitted.

```
keys [c:4 eb g bb]:2         // c:4 establishes o4; eb, g, bb are o4
keys [f:3 a c eb]:2          // f:3 sets o3; a, c, eb are o3
keys [bb:3 d:4 f a]:1        // Octave crossings must be explicit
```

### 7.7 Repetition

`()*N` repeats a phrase. This is the same notation shared with the drum step sequencer notation.

```
clip bass_a [bars 4] {
  // Repeat the entire phrase 4 times
  bass (c:3:8 c f::4 g::2)*4

  // Repeat only a part
  bass c:3:8 (c eb)*3 f::4 g::2
}

clip chords_a [bars 4] {
  // Repeat a chord progression
  keys (cm7:4:2 fm7::1)*2
}
```

Octave/duration carry-over within repetitions does not reset to the beginning on each iteration; it carries over the state from the end of the previous iteration.

#### Whitespace and grouping

- Any amount of whitespace (spaces, tabs, **newlines**) is allowed around `(`, `)`, `*`, and the digits of `N`. All of the following are equivalent:

```
(c d e f)*4
( c d e f )*4
(c d e f) * 4
(c d e f)*  4
(
    c d e f
    g a b c
) * 8
```

- When `*N` is **omitted**, `( ... )` acts as a plain grouping bracket: its contents are expanded as-is. Useful when you want to wrap a phrase visually, or to add/remove the `*N` suffix without touching the parentheses.

```
lead ( c d e f )    // ≡  lead c d e f
```

### 7.8 Articulation (Gate Control)

Controls the gate duration (Note On to Note Off period) of notes through articulation.

#### Normal

Unmodified notes have the instrument's `gate_normal` applied.

```
clip bass_a [bars 1] {
  bass c:3:8 c f::4 g::2
  // → Each note's duration × 80% (bass's gate_normal) is the Gate On period
}
```

#### Staccato `'`

Appending `'` to the end of a note applies `gate_staccato`.

```
clip bass_stac [bars 1] {
  bass c:3:8' c' f::4' g::2
  // → Each note's duration × 40% (bass's gate_staccato) is the Gate On period
}
```

#### Direct Gate Ratio Specification `gN`

To change the gate ratio for a specific note, specify the percentage directly with `gN`.

```
clip bass_mix [bars 1] {
  bass c:3:8 eg95 f::4 g::2
  // → Only e is 95%, others use gate_normal (80%)
}
```

#### Combinations

Dotted note + staccato and dotted note + direct gate specification are also possible.

```
clip bass_combo [bars 1] {
  bass c:3:4.' d:8              // Dotted quarter + staccato
  bass e:3:4.g30 f:8            // Dotted quarter + Gate 30%
}
```

#### Direct Velocity Specification `vN`

Appending `vN` to a note overrides the MIDI velocity for that single Note On.

- `N` must be in the range `0` – `127` (MIDI velocity range).
- When `vN` is omitted, the compiler emits velocity `100` for the Note On.
- `vN` applies to the Note On only; the corresponding Note Off velocity remains `0`.
- `vN` is independent of the gate suffix (`'` / `gN`) and dotted suffix (`.`), and can be combined with any of them.

```
clip bass_velocity [bars 1] {
  bass c:3:4v127 d:4 e:4v40 f:4         // accent, normal, ghost, normal
  bass c:3:4.v90 d:4'v110 e:4g95v100    // suffixes can be combined
}
```

#### Suffix Modifier Ordering

- **Dotted `.`** is bound to the duration and must immediately follow the duration field (`c:3:4.`); it is not part of the order-independent suffix set.
- The three articulation/velocity modifiers — `'` (staccato), `gN` (direct gate ratio), `vN` (direct velocity) — share the following rules:
  - **Order-independent** among each other: `c:3:4g95v100` and `c:3:4v100g95` parse to the same note.
  - **Each modifier may appear at most once** per note. A duplicated modifier (e.g. `c:3:4v100v90`, `c:3:4g30g50`) is a parse error.
  - **`'` and `gN` are mutually exclusive** because both determine the gate ratio. Specifying them together (e.g. `c:3:4'g95`) is a parse error.
- **No whitespace** is allowed between the note body and any suffix, or between suffixes themselves.

#### Notation Summary

| Notation | Meaning | Example |
|----------|---------|---------|
| `c:3:4` | Normal (gate_normal applied, velocity 100) | Gate On = duration × 80%, Velocity = 100 |
| `c:3:4'` | Staccato (gate_staccato applied) | Gate On = duration × 40% |
| `c:3:4.` | Dotted note (1.5× duration, gate_normal applied) | Gate On = dotted duration × 80% |
| `c:3:4.'` | Dotted + staccato | Gate On = dotted duration × 40% |
| `c:3:4g95` | Direct gate ratio specification (95%) | Gate On = duration × 95% |
| `c:3:4.g30` | Dotted + direct gate ratio specification (30%) | Gate On = dotted duration × 30% |
| `c:3:4v127` | Direct velocity specification (127) | Velocity = 127 |
| `c:3:4.g30v90` | Dotted + Gate 30% + Velocity 90 (g/v are order-independent) | Gate On = dotted duration × 30%, Velocity = 90 |
| `c:3:4.v90g30` | Same as above (g/v swapped — same meaning) | Gate On = dotted duration × 30%, Velocity = 90 |

#### Gate Duration Calculation

```
gate_duration = note_duration × (gate_percent / 100)
rest_duration = note_duration - gate_duration
```

Example: At BPM 120, a quarter note (500ms) with gate_normal: 80 results in Gate On: 400ms, Gate Off: 100ms.

#### Retrigger Guarantee

By providing a Gate Off period, consecutive notes are guaranteed to retrigger the EG (envelope generator) from the Attack phase each time.

With `gate_normal: 100` (legato), there is no Gate Off period, so retrigger behavior depends on the synth's retrigger settings.

#### Minimum Gate Off Duration

If the calculated Gate Off period from the gate ratio is less than 5ms, a minimum of 5ms Gate Off is enforced (to guarantee retriggering). However, this restriction does not apply when `gate_normal: 100` (intentional legato).

### 7.9 Multi-line Notation

When consecutive lines with the same instrument name appear within a clip, they are **merged into a single timeline** as a continuation of the previous line. This allows long clips to be split for readability. Octave and duration carry-over is maintained across lines. How many bars per line is up to the writer.

```
// 4 bars as 4 lines, one bar each
clip bass_a [bars 4] {
  bass c:3:8 c f::4 g::2
  bass ab:3:8 g eb::4 c::2
  bass c:3:4 eb f g
  bass ab:3:2 g::2
}

// 4 bars as 2 lines, two bars each
clip bass_b [bars 4] {
  bass c:3:8 c f::4 g::2 ab:3:8 g eb::4 c::2
  bass c:3:4 eb f g ab:3:2 g::2
}

// Writing everything on a single line is also fine
clip bass_c [bars 4] {
  bass c:3:8 c f::4 g::2 ab:3:8 g eb::4 c::2 c:3:4 eb f g ab:3:2 g::2
}
```

Concatenation rules:

- Comment lines or blank lines between two lines do not break continuity (they are still merged)
- `octave` / `duration` / dotted (`.`) state carries over across lines
- Only **consecutive lines with the same instrument name** are merged. As soon as a different instrument name appears, that line is treated as a new **parallel layer** (starting from `current_tick = 0`, with carry-over also reset)

#### Parallel Layers and the `---` Divider

When you want to **stack multiple lines in parallel**, either use a different instrument name, or insert `---` (a standalone line of three hyphens). The lines before and after `---` are treated as separate parallel layers even if they use the same instrument name (both start at `tick 0`, and carry-over is reset).

```
clip layered [bars 1] {
  // Stacking the same chord instrument as two layers
  chord [c:4 e g]:1
  ---
  chord [g:5 b:5 d:6]:1
}

// Lines for different instruments are automatically separate layers (no --- needed)
clip mixed [bars 1] {
  lead  c:5:4 d e f
  bass  c:3:1
}
```

Syntax rules for `---`:

- The hyphens must be exactly **3 characters**. `--` or `----` are not recognized as a divider
- Leading and trailing horizontal whitespace (space, tab) is allowed
- The line must end with a newline / EOF / `}` (the end of a clip body)
- `---` may also appear inside a drum clip body, but is currently consumed as a no-op (reserved for future layer support)

The same applies to drums: lines with the same instrument name are merged. Probability rows correspond only to the hit row immediately above them.

```
clip drums_a [bars 2] {
  use tr808
  resolution 16

  bd    x|x|x|x
        ..5...7.
  bd    x.x.|x|x.x.|x
        ....3.......5.

  hh    x.o.x.o.x.o.x.o.
        ..3...5...3...5.
  hh    x.o.x.o.X.o.x.o.
        ..5...7.....3...
}
```

### 7.10 Bar Jump (`>N`)

`>N` forcibly moves the current position to the beginning of bar N (1-based). Useful when bar calculations get off during live coding.

```
clip bass_a [bars 4] {
  // >N forcibly moves to the beginning of the specified bar
  bass c:3:1 d:3:1 >3 e:3:4 f:3:4 g:3:4 a:3:4 >4 g:3:1
  //   ^^^^^^^^^^^^     bars 1-2
  //              >3  jump to the beginning of bar 3
  //                 ^^^^^^^^^^^^^^^^^^^^^^^^ bar 3
  //                                      >4 jump to the beginning of bar 4
  //                                         ^^^^ bar 4
}
```

Rules:

- `>N` forcibly moves the current position to the beginning of bar N (1-based)
- If the current position is before bar N → pad with rests
- If the current position is past bar N → truncate the excess
- `>N` outside the bars range is a parse error (e.g., `>5` with `[bars 4]`)

Can be used with pitched instruments, drums, and the CC step mode alike. It is a different symbol from `|` (beat boundary snap), so there is no confusion.

```
clip drums_a [bars 4] {
  use tr808
  resolution 16

  bd    x|x|x|x >2 x.x.|x|x.x.|x >3 x|x|x|x >4 x.x.x.x.x.x.x.x.
  snare |x||x   >2 |x||X         >3 |x||x   >4 |x|x.x.X...
}
```

### 7.11 `|` Beat Boundary Snap (Pitched Instruments)

Clip lines for pitched instruments (chord / lead / bass, etc.) can also use `|` to align to beat boundaries. The accumulated length (in ticks) up to the `|` is inspected and one of the following is performed:

- Accumulated length < 1 beat → **pad the gap with rests** and advance to the next beat boundary
- Accumulated length > 1 beat → **roll back to the previous beat boundary** (trim the trailing notes already emitted by the excess)

Notes affected by the rollback are handled as follows:

- A note starting at or after the beat boundary → not played
- A note still sounding across the beat boundary → stopped 5ms before the boundary regardless of its gate setting (the same length as the minimum Gate Off period in 7.8). A note starting less than 5ms before the boundary is stopped as soon as it starts
- A note that stops sounding exactly at or before the beat boundary → unchanged. A gate 100% note ending exactly on the boundary connects to the next note in legato

The internal implementation differs from the cell-based snap used by drums and CC (which works in `beats_per_step` units), but the user-visible meaning is identical.

```
// Underflow: an 8th note × 1 = half a beat. `|` pads with rests up to the next beat boundary.
//      → the following d:3 sounds from the start of beat 2
bass c:3:8 | d:3:4

// Overflow: 8th × 5 = 2.5 beats. `|` rolls back to the previous beat boundary, dropping the 5th c.
//      → effectively plays as four c's (two beats) and d:3 sounds from the start of beat 3
bass c:3:8 c c c c | d:3:4

// Mid-note: a dotted quarter = 1.5 beats. `|` rolls back to the end of beat 1, and c stops 5ms before it.
//      → d:3 sounds from the start of beat 2
bass c:3:4. | d:3:4
```

`|` only aligns in 1-beat units (the beat length specified by `time`). Combined with multi-line notation (Section 7.9), it is also useful for snapping the end of a line exactly to a beat boundary.

### 7.12 Chords (Bracket Notation)

Enclosing notes in square brackets makes them sound simultaneously. Multiple Note On messages are sent on the same MIDI channel.

```
clip chords_a [bars 2] {
  keys [c:4 eb g bb]:2         // The first c:4 establishes o4; subsequent notes can omit it
  keys [f:3 a c eb]:2          // f:3 sets o3
  keys [bb:3 d:4 f a]:1        // Octave crossings must be explicit
}

// Two notes are also fine
clip fifths [bars 1] {
  keys [c:3 g:3]:2
  keys [f:3 c:4]:2
}
```

### 7.13 Chord Name Notation

Format: `instrument_name chord_name:octave:duration`

```
clip chords_named [bars 2] {
  keys cm7:4:2
  keys f7:3:2
  keys bbM7:3:1              // M7 = alias for Maj7
}

// Both Maj and M can be used
clip chords_alias [bars 2] {
  keys cMaj7:4:2             // Maj7
  keys cM7:4:2               // M7 (same meaning)
}
```

Chord name suffixes:

| Suffix | Alias | Meaning |
|--------|-------|---------|
| `M` | `Maj` | Major |
| `M7` | `Maj7` | Major seventh |
| `m` | — | Minor |
| `m7` | — | Minor seventh |
| `7` | — | Dominant seventh |
| `dim` | — | Diminished |
| `dim7` | — | Diminished seventh |
| `aug` | — | Augmented |
| `M7#5` | `Maj7#5` | Augmented major seventh |
| `m7b5` | — | Half-diminished |
| `mM7` | `mMaj7` | Minor-major seventh |
| `sus4` | — | Suspended fourth |
| `sus2` | — | Suspended second |
| `6` | — | Sixth |
| `m6` | — | Minor sixth |
| `9` | — | Ninth |
| `m9` | — | Minor ninth |
| `add9` | — | Add nine |
| `13` | — | Thirteenth |
| `m13` | — | Minor thirteenth |

`/` is reserved for future slash chords (chord inversions with a specified bass note).

Bracket notation and chord name notation can be mixed.

```
clip chords_mixed [bars 2] {
  keys cm7:4:2
  keys [f:3 a:3 c:4 eb:4]:2    // Use individual note specification where specific voicing is desired
  keys bbM7:3:1
}
```

### 7.14 Arpeggio

Append `arp(direction:step)` to a chord to play its tones one at a time. **The chord can be either a bracket chord (`[c eb g]`) or a chord name (`cm`, `cm7`, etc.)**.

```
keys cm7:4:4 arp(up:32)
//         ^ Total length (quarter note)
//                  ^^ Length of each note (32nd note)
```

```
clip arp_a [bars 1] {
  keys [c:4 eb g bb]:1 arp(up:16)       // Fill one bar with ascending 16th notes
}

clip arp_b [bars 1] {
  keys cm7:4:2 arp(down:16)             // Two beats each
  keys fm7 arp(updown:16)               // Inherits o4 and :2
}

clip arp_c [bars 1] {
  keys [c:4 e g]:1 arp(random:8)        // Each note is drawn at random
}

clip arp_d [bars 1] {
  keys cm7:4:4. arp(up:16) g7:4:8 r:2   // Total length is a dotted quarter note
  ---
  keys [c:3 g]:1 arp(up:8.)             // Each note is a dotted 8th note
}
```

- Direction: `up` (ascending), `down` (descending), `updown` (up and back down), `random`
- Step: `4`, `8`, `16`, `32`, `64`, etc. Write a dotted value as `16.`. It cannot be omitted, and `0` is a syntax error
- Whitespace is allowed inside the parentheses: `arp( up : 16 )`

#### How lengths are determined

| | Where to write it | When omitted |
|---|---|---|
| Total length | The chord's duration (`cm7:4:4` / `[c e g]:4`) | Inherits the previous duration (7.6) |
| Length of each note | The step of `arp` | Error |

- The note sequence **loops** until the total length is filled. The quarter-note `[c:4 e g]:4 arp(up:32)` plays eight notes: `c e g c e g c e`.
- The sequence is cut off at the total length, even mid-cycle. If the last note would run over, it is shortened to fit.
- Each chord starts from the first note of its sequence.
- Dots on the chord and on `arp` are independent.
- Following notes inherit the chord's duration, not the step of `arp`.
- Put `'` / `gN` / `vN` (7.8) on the chord; they apply to each note: `cm7:4:4g50v90 arp(up:16)`

#### Note order by direction

- `up` / `down` / `updown` order the tones by pitch. The order you write them in does not matter.
- `updown` does not play either end twice (e.g. `[c e g]` → `c e g e c e g e …`).
- `random` draws every note independently and draws again on each loop. **The same pitch is never played twice in a row**. The same note name in a different octave may follow.
  - This rule also applies where one `random` arpeggio directly follows another, and where the clip loops. It does not apply when a rest or a plain note comes in between.
  - If the chord effectively has only one pitch, that pitch keeps playing.

#### Migrating from the old syntax

The former `arp(up, 16)` and `arp(up)` are now syntax errors.

| Old | New |
|---|---|
| `cm7:4:1 arp(up, 16)` | `cm7:4:1 arp(up:16)` (loops for the whole note instead of ending after one pass) |
| `cm7:4:16 arp(up)` | `cm7:4:4 arp(up:16)` |
| `(cm7 arp(up, 16))*4` | `cm7:4:1 arp(up:16)` |

### 7.15 Drums (Step Sequencer Notation)

Use `use` to specify a kit and `resolution` to set the note resolution per character. `resolution` must be 4 or more; 3 or less is a syntax error.

```
clip drums_a [bars 1] {
  use tr808
  resolution 16          // 1 character = 16th note

  bd    x|x|x|x
  snare |x||x
  hh    x.o.x.o.x.o.x.o.
}
```

#### Hit Symbols

| Symbol | Meaning | MIDI Velocity |
|--------|---------|---------------|
| `x` | Normal hit | 100 |
| `X` | Accent | 127 |
| `o` | Ghost note | 40 |
| `.` | Rest | - |

Spaces within pattern strings are ignored. You can freely insert spaces for readability.

A drum row (hit row or probability row) cannot have a trailing `//` comment (it causes a parse error). Put comments on a separate line.

```
// All equivalent
bd    x...x...x...x...
bd    x.  x.  x.  x.  x.  x.  x.  x.
bd    x...  x...  x...  x...
```

#### `|` Beat Boundary Snap

`|` aligns the current position to a beat boundary (every 4 cells at resolution 16, every 2 cells at resolution 8). The number of cells from the most recent `|` (or the start of the line) up to but not including this `|` is converted via `beats_per_step` and handled as follows:

- Cell count ≤ 1 beat → **pad the gap with `.` (rests)** and advance to the next beat boundary
- Cell count > 1 beat → **truncate down to the previous beat boundary** (the excess cells are discarded)

The underflow-only case matches the previous behavior:

```
bd    x|x|x|x
// Expands to: x...x...x...x...

snare |x||x
// Expands to: ....x.......x...
```

- A leading `|` makes the first beat entirely rests
- Consecutive `||` skips an entire beat

In the overflow case, the cells before `|` are rolled back to the beat boundary:

```
bd    x.x.x.x.x. |
// 5 cells (1 beat + 1 cell) → rolled back to the previous beat boundary, leaving 4 cells
// Expands to: x.x.x.x.

bd    xxxxx |
// Likewise, the 1 excess cell is rolled back, leaving 4 cells
// Expands to: xxxx
```

#### `>N` Bar Jump

The `>N` from Section 7.9 is also available on drum rows. Whitespace around it is optional.

```
clip drums_jump [bars 4] {
  use tr808
  resolution 16

  // Same meaning whether or not spaces are inserted
  bd    x. x. >3 xx xx
  snare x.x.>3xxxx
}
```

`|` (beat boundary snap) and `>N` (bar jump) are distinct symbols and can be freely combined on the same row.

#### Repetition

`()*N` repeats a step pattern. This is the same notation shared with pitched instrument repetition (Section 7.6).

```
hh    (x.x.)*4              // Repeat x.x. four times
hh    (x.o.)*3 xxxx         // Change only the last beat
```

As in §7.6, any amount of whitespace (spaces, tabs, newlines) is allowed around `(`, `)`, `*`, and the digits. Omitting `*N` turns `( ... )` into a plain grouping that simply expands its contents (`(x.x.)` ≡ `x.x.`).

#### Probability Row

A per-step triggering probability can be written directly below a hit row (optional).

```
clip drums_a [bars 1] {
  use tr808
  resolution 16

  hh    x.o.x.o.x.o.x.o.
  // Probability: thin out ghost notes for a random feel
        ..5...7...3...5.
}
```

- Digits `1`-`9` = 10%-90%
- `.` or space = 100% (can be omitted)
- `0` = 0% (effectively muted)
- Digits at positions without hits are ignored
- If the probability row is omitted, everything is 100%
- The probability check is performed on every loop iteration
- `|` beat boundary snap is supported. Underflow is padded with `.` (100%) and overflow is truncated down to the previous beat boundary. Same expansion rules as hit rows
- `>N` bar jump is supported. Same expansion rules as hit rows
- `()*N` repetition is supported. Same expansion rules as hit rows
- Spaces within the pattern string are ignored. You can freely insert spaces just like in hit rows

```
clip drums_a [bars 1] {
  use tr808
  resolution 16

  // Align probability rows with |
  bd    x|x|x|x
        .5|.7|.3|.5|

  // Repeat probability patterns with ()*N
  hh    (x.o.)*4
        (..5.)*4
}
```

### 7.16 CC Automation

Uses CC aliases defined on an instrument to send MIDI Control Change messages within a clip. There are two modes: step mode and time-based + interpolation mode.

#### Step Mode

One step is always a 16th note (16 steps per bar in 4/4). Values are 0-127 (decimal).
A pitched-instrument clip cannot contain a `resolution` line (`resolution` is for drum clips only).

```
clip bass_a [bars 1] {
  bass c:3:8 c f::4 g::2

  // Specify values in 16 steps
  bass.cutoff    0 10 20 30 40 50 60 70 80 90 100 110 120 127 127 127
  bass.resonance 40 40 40 40 60 60 60 60 80 80 80 80 127 127 127 127
}
```


Step mode accepts the same cell-column meta tokens as drum rows:

| Symbol | Meaning |
|--------|---------|
| `0`-`127` | Emit the CC value at that step |
| `.` | **Do not emit a CC message at that step** (the host-side value is retained) |
| `\|` | Beat boundary snap. Underflow is padded with `.` (= no emission); overflow is truncated to the previous beat boundary |
| `>N` | Jump to the start of bar N. Same semantics as drums |
| `(...)*N` | Grouping and repetition |

Using `.` makes it natural to express "move CC only at the note positions."

```
clip bass_sync [bars 1] {
  bass    c:3:8 c f::4 g::2

  // Modulate cutoff in sync with note onsets (= place values only where notes are)
  bass.cutoff 30 . . 60 . . . . 90 . . . . . . .
  //          ^^^^^^^ 30 at beat 1, 60 at step 4, 90 at step 9
  //          At the `.` steps no message is sent, so the host-side value is retained
}
```

Repetition and bar jumps can be combined as well:

```
clip bass_pattern [bars 4] {
  bass (c:3:8 c f::4 g::2)*4

  // Repeat a single-bar pattern four times
  bass.cutoff (30 . . 60 . . . . 90 . . . . . . .)*4

  // Skip directly to a different pattern in bar 3
  bass.resonance 40 . . . 60 . . . >3 80 . . . 127 . . .
}
```

#### Time-based Mode

Send CC values at arbitrary timings with `value@bar.beat`.

```
clip bass_b [bars 4] {
  bass c:3:8 c f::4 g::2

  // Point specification (value changes immediately)
  bass.cutoff 0@1.1 64@2.1 127@3.1 64@4.1

  // Linear interpolation: connect with - (intermediate values are auto-generated)
  bass.cutoff 0@1.1-127@3.1 64@4.1

  // Algorithm switching: change abruptly at the start of bar 2
  mod_osc.algorithm 0@1.1 64@2.1 127@3.1
}
```

Connecting with `-` linearly interpolates between two points, progressively sending CC messages. The engine automatically determines the interpolation send interval.

#### Exponential Curve Interpolation

Use `-exp` instead of `-` for exponential curve interpolation. Suitable for parameters that change logarithmically, such as filter cutoff.

```
clip bass_c [bars 4] {
  // Linear interpolation
  bass.cutoff 0@1.1-127@4.4

  // Exponential curve (rises slowly then shoots up at the end)
  bass.cutoff 0@1.1-exp127@4.4
}
```

#### Mixing Both Modes

Within the same clip, step mode and time-based mode can be used on different CC parameters. Mixing both modes on the same CC parameter is not allowed.

```
clip bass_mix [bars 2] {
  bass c:3:8 c f::4 g::2

  // cutoff uses step mode
  bass.cutoff 0 10 20 30 40 50 60 70 80 90 100 110 120 127 127 127

  // pan uses time-based mode
  pad.pan 0@1.1-127@2.4
}
```

---

## 8. Scene Definition (scene)

Defines a combination of clips to play simultaneously.

```
scene intro {
  drums_a
  bass_a
}

scene verse {
  drums_a
  bass_a
  lead_a
}
```

### 8.1 Probability

Appending a digit (1-9) after a clip name specifies the triggering probability. Evaluated on each loop.

The probability digit is read even across a newline: if the line after a clip name starts with a digit (1-9) alone, it is taken as the probability of that clip.

```
scene verse {
  drums_a
  bass_a
  lead_a 7                   // Plays with 70% probability
  chords_a 5                 // 50%
}
```

- `1`-`9` = 10%-90%
- Omitted = 100%

### 8.2 Shuffle

Separating multiple clip candidates with `|` causes one to be randomly chosen per loop.

```
scene chorus {
  drums_a | drums_funk       // One or the other plays each loop
  bass_a
  lead_a
  chords_a | chords_open     // Chords also change each time
}
```

### 8.3 Weighted Shuffle

Specify weights with `*N`.

```
scene verse_v2 {
  drums_a*3 | drums_funk     // drums_a 75%, drums_funk 25%
  bass_a
}
```

### 8.4 Tempo Changes

Tempo changes can be specified within a scene.

```
// +5 BPM per loop
scene buildup {
  drums_a
  bass_a
  tempo +5
}

// Reset to a fixed value with a literal
scene drop {
  drums_a
  bass_a
  tempo 120
}
```

See §4 for evaluation timing and syntax details. Highlights:
- Applied once per scene **loop boundary**; the BPM does not change in the middle of a loop.
- `+N` / `-N` accumulate; the absolute `N` form re-sets to N each loop (idempotent).
- Any amount of in-line whitespace (e.g. `tempo + 5`, `tempo +  \t  5`) is allowed between the sign and the number; newlines are not.

### 8.5 Combinations

Probability, shuffle, and tempo changes can be combined.

```
scene breakdown {
  drums_a | drums_poly
  bass_a 6                                // Plays with 60% probability
  arp_a | arp_b | arp_c 8                 // Random selection from 3, then 80% probability
  tempo +2                                // Gradually accelerate
}
```

### 8.6 Initial Mute (`mute` Prefix)

Prefixing a clip line inside a scene with `mute` causes the **clip to be loaded in a muted state** when the scene becomes active. The tick advances in sync with the other clips, so a later `unmute <clip>` lets it rejoin instantly with the phase preserved.

```
scene verse {
  drums_a
  mute bass_a                // bass_a starts muted in verse
  lead_a
}

scene chorus {
  drums_a
  bass_a                     // chorus starts with it unmuted
  lead_a
}
```

- The `mute` prefix can be **combined** with shuffle candidates and probabilities:

  ```
  scene breakdown {
    mute drums_a | drums_poly  // whichever is picked is loaded muted
    mute lead_a 7              // 70% probability candidate, but starts muted
  }
  ```

- Dynamic toggling is still done with the top-level `mute <clip>` / `unmute <clip>` (§10.3.2).
- An `unmute` prefix is **not supported** (the default is unmuted).
- Switching to another scene **re-initializes** the mute state from the new scene's `mute` prefix declarations. Mute state changes made dynamically while the previous scene was active are not carried over.

---

## 9. Session Definition (session)

Defines the playback order of scenes. Used to describe the overall structure of a song.

```
session main {
  intro [repeat 4]
  verse [repeat 8]
  chorus [repeat 8]
  verse [repeat 8]
  chorus [repeat 16]
  outro                    // Omitting count = 1 time
}
```

Sessions can also be overwritten by eval. Overwriting takes effect from the next scene transition.

#### Update-triggered 4-bar grid early transition (same grid as §7)

When, during session playback, an element referenced by the session — a clip in use, the composition of the playing scene, or the session definition itself — is overwritten by eval, the currently playing scene does **not wait until its loop (bars) finishes playing**; it is forcibly switched to the next entry (a different scene) on the **nearest boundary of the same 4-bar grid (bars played since the song head)** as in §7. Even for a scene with long bars, the switch latency is bounded to at most 4 bars.

- **Trigger**: any of (1) overwriting a clip used by the playing scene, (2) overwriting the composition of the playing scene (its `scene` definition), or (3) overwriting the playing session definition. Without an update, each entry's `[repeat N]` / `[loop]` is consumed to the end as usual (no early transition occurs).
- **Repeat handling**: an early transition discards the current entry's remaining `[repeat]` and advances to the next entry. A `[loop]` entry (which normally does not advance) is also forced to the next entry when update-triggered.
- **On session definition overwrite**: the new session definition staged as pending is swapped into the new runner at the **entry boundary** as before. The early transition only brings that entry boundary forward onto the 4-bar grid; it does not change the swap-timing semantics itself.
- Per-clip replacement (§7) and the session's scene early transition are both evaluated on the same `transport_tick` (ticks played since the song head) 4-bar grid, so they stay aligned with each other.

Adding `[loop]` to a scene within a session causes it to loop infinitely and not advance to the next. To advance, eval a new play command (or the update-triggered forced transition above).

```
session jam {
  intro [repeat 4]
  verse [loop]             // Stays here. Advance manually
  chorus [repeat 8]
  outro
}
```

---

## 10. Playback Control

### 10.1 Scene Playback

```
// Play once (default)
play verse

// Specify repeat count
play chorus [repeat 8]

// Infinite loop
play verse [loop]
```

- `play scene_name` — play once and stop
- `play scene_name [repeat N]` — repeat N times and stop
- `play scene_name [loop]` — infinite loop. Continues until the next play is eval'd

### 10.2 Session Playback

```
// Play once
play session main

// Loop the entire session infinitely (returns to the beginning after reaching the end)
play session main [loop]

// Repeat the entire session N times
play session main [repeat 3]
```

- A session name is required after `play session`. `play session` without a name and `play session [loop]` are syntax errors (so a scene named `session` cannot be played with `play`)
- A name that merely starts with `session` is treated as a scene name. `play session_a` plays the scene `session_a`

### 10.3 Stop

```
// Stop everything (tick and phase reset; active_scene released)
stop

// Stops globally only when the name matches the currently playing scene/session (no-op otherwise)
stop verse
stop main

// To mute a specific clip, use `mute <clip>` described in §10.3.2
// (`stop <clip>` was removed by Issue #43; the old `stop drums_a` is now `mute drums_a`)
```

After `stop `, LSP completion offers the defined scene and session names.

### 10.3.1 Pause and Resume (pause / resume)

Use these when you want to freeze the tick (time) and later resume "from that exact point". The difference from `stop` is that the phase (position inside the loop) is preserved. See §10.4 for a detailed comparison.

```
// Pause globally (freeze tick, send AllNotesOff)
pause

// Resume from where it was frozen
resume

// Named target: only pauses globally when the name matches the current scene/session
pause verse            // Pauses globally if verse is playing; no-op otherwise
pause main             // Pauses globally if session "main" is playing

// A clip name freezes just that clip (other clips keep advancing)
pause drums_a          // Freezes only drums_a; other clips continue
resume drums_a         // Resumes drums_a from its frozen position

// Named resume only restores globally when the paused prev name matches
resume verse           // Global resume only if the paused prev was verse
```

- `pause` / `resume` — no-argument form acts on the whole playback
- `pause <scene/session>` / `resume <scene/session>` — acts on the whole playback only on name match. Mismatches are **no-ops** (per §11: never stop the sound)
- `pause <clip>` / `resume <clip>` — acts on a single clip. Unknown clip names in `active_scene` are **no-ops**
- On name mismatch, eval returns `PausedNoop { reason }` / `ResumedNoop { reason }`. The LSP raises a diagnostic Warning up front.
- After `pause ` / `resume `, LSP completion offers the defined scene, session, and clip names

### 10.3.2 Muting and Unmuting Clips (mute / unmute)

Use these when you want to stop the sound while keeping tick advancing (so the phase stays aligned). The behavior mirrors the clip mute in DAWs, and `unmute` rejoins instantly with the phase preserved. In contrast with `pause <clip>` (which freezes the tick as well), `mute <clip>` keeps the tick running so the beat stays aligned with the other clips.

```
// Mute a clip inside active_scene (tick continues; sends AllNotesOff)
mute drums_a

// Release the mute (starts sounding immediately, phase preserved)
unmute drums_a
```

- `mute <clip>` / `unmute <clip>` — **clip-only** commands; scene / session names are not accepted
- Bare `mute` / `unmute` is a parse error (global scene/session control belongs to `stop` / `pause`)
- Clip names not present in active_scene are **no-ops** (`MutedNoop { reason }` / `UnmutedNoop { reason }`)
- The LSP raises a Warning up front when the target clip is undefined
- After `mute ` / `unmute `, LSP completion offers the defined clip names
- `unmute` is idempotent — running it on a clip that is not muted simply returns `Unmuted`
- To declare an **initial mute state** on the scene definition side, see §8.6 "Initial Mute (`mute` Prefix)". The roles are split: top-level `mute <clip>` is **dynamic runtime toggling**, while the in-scene `mute` prefix is the **initial state at scene activation**.

### 10.4 Playback Control Semantics (stop / pause / mute)

> **Implementation status**:
> - `stop` / `stop <scene>` / `stop <session>` are implemented
> - `stop <clip>` has been **removed** (Issue #43). The former behavior moved to `mute <clip>`
> - `pause` / `resume` are **implemented** (every pause/resume row in §10.4.1, Issue #44)
> - `mute <clip>` / `unmute <clip>` are **implemented** (Issue #43)
> - MIDI hardware output was wired up in Issue #48 via `--midi-device <port>`.
> - Issue #49 **adds multi-device MIDI routing**. When the DSL declares multiple
>   `device` blocks, the engine opens one connection per device at startup and
>   dispatches MIDI events based on the `instrument.device` / `kit.device` of
>   the originating clip. See §1.2 "Multi-Device MIDI Routing" for details.
> - Issue #50 **adds MIDI System Real-Time Start (0xFA) / Stop (0xFC) emission**.
>   On `play` / `stop`, the messages are sent to every device whose `device`
>   block declares `transport = true` (the default). See §10.5 for details.
> - PR #88 **adds MIDI System Real-Time Timing Clock (0xF8) emission at 24 PPQN**.
>   While the engine is between `play` and `stop`, every `transport = true`
>   device receives 24 clocks per quarter note. The first Clock is emitted
>   together with Start, so external gear can lock onto tempo right at
>   beat 0 as required by the MIDI spec. See §10.5 for details.
> - Continue (0xFB) and Song Position Pointer (0xF2) emission are tracked
>   for future issues.

lcvgc provides **three independent kinds of "stop" operations**, each with different effects on tick (time), sound, and phase (current position inside a loop).

#### 10.4.1 Behavior comparison of all operations

| Operation | Target | tick | Sound | Phase | active_scene | How to resume |
|---|---|---|---|---|---|---|
| `play <scene/session>` | Whole | Starts from 0 | Starts sounding | Reset | Built | - |
| `stop` | Whole | Stops | AllNotesOff | Reset (next time from 0) | Released | `play` from the top |
| `stop <scene/session>` | Whole (only on name match) | Stops | AllNotesOff | Reset | Released | `play` from the top |
| `pause` | Whole | Stops | AllNotesOff | **Preserved (frozen)** | Retained | `resume` continues |
| `pause <session>` | Whole (only on name match) | Stops | AllNotesOff | Preserved (frozen) | Retained | `resume [<session>]` continues |
| `pause <scene>` | Whole (only on name match) | Stops | AllNotesOff | Preserved (frozen) | Retained | `resume [<scene>]` continues |
| `pause <clip>` | clip | Only that clip stops | AllNotesOff (that ch.) | Only that clip frozen | Retained | `resume <clip>` continues |
| `resume` | Whole | Resumes | Starts sounding | - | - | - |
| `resume <session>` | Whole (only on name match) | Resumes | Starts sounding | - | - | - |
| `resume <scene>` | Whole (only on name match) | Resumes | Starts sounding | - | - | - |
| `resume <clip>` | clip | Resumes | Starts sounding | - | - | - |
| `mute <clip>` | clip | **Continues** | AllNotesOff (that ch.) | Preserved | Retained | `unmute <clip>` rejoins instantly |
| `unmute <clip>` | clip | Continues | Starts sounding | - | - | - |

**Name-mismatch behavior** (per §11: never stop the sound):

| Situation | Behavior |
|---|---|
| `pause <name>` where name is neither the current scene/session nor a clip in active_scene | No-op (state unchanged). Eval returns `PausedNoop { reason }`. LSP raises a Warning up front. |
| `resume <name>` where name is neither the paused prev scene/session name nor a clip in active_scene | No-op. Eval returns `ResumedNoop { reason }`. LSP raises a Warning up front. |
| `mute <name>` / `unmute <name>` where name is not a clip in active_scene | No-op. Eval returns `MutedNoop { reason }` / `UnmutedNoop { reason }`. LSP raises a Warning up front for unknown clips. |
| `stop <name>` where name does not match the current scene/session | No-op (delegated to StateManager; state unchanged) |
| `resume` while not paused | No-op (`ResumedNoop { reason: "not paused" }`) |
| `pause` while stopped | No-op (`PausedNoop { reason: "nothing is playing" }`) |
| Re-running `pause` while already paused | No-op (no nested Paused) |
| `stop` while paused | Clears Paused and transitions to Stopped |
| `stop <name>` while paused | Transitions to Stopped if the prev scene/session name matches; no-op otherwise |
| `play <scene/session>` while paused | Clears Paused and starts fresh playback from tick 0 |

**Relationship between per-clip `pause <clip>` and whole `resume`**: A whole `resume` resumes every clip in `active_scene`, so any individually-paused clip is resumed at the same time (pause/resume is the symmetric operation). If you want to keep a specific clip frozen, run `pause <clip>` again after the `resume`.

#### 10.4.2 Differences among clip-targeting operations

| Operation | tick | Sound | Use case |
|---|---|---|---|
| `stop <clip>` | — | — | **Does not exist** (removed by Issue #43; the former behavior moved to `mute <clip>`) |
| `pause <clip>` | Stops | Silent | You want to resume **from that exact point** later |
| `mute <clip>` | Continues | Silent | You want to **rejoin in phase** later (equivalent to DAW clip mute) |

#### 10.4.3 tick × sound matrix (clip-targeting)

|  | Has sound | No sound |
|---|---|---|
| tick continues | Normal playback | `mute` |
| tick stops | (no such op) | `pause` |

#### 10.4.4 What is "phase"?

**Phase** refers to the **current position inside a loop** (which beat, which tick). Since every clip in lcvgc has its own `total_ticks` and loops independently, phase determines how that clip's beats align with the others.

##### Example: `drums_a` is a 4-beat loop, currently playing beat 3

```
drums_a: |1---2---3---4---|
              ↑ you are here (phase = beat 3)
```

##### With `mute <clip>` (phase preserved)

```
drums_a: |1---2---3---4---|1---2---3---4---|
              ↑ mute    ↑ unmute
                        resumes here = beat 4
```

- Beats stay aligned with the other clips; the clip rejoins naturally
- Equivalent to the clip mute in DAWs (e.g. Ableton)
- Feels the same as briefly pulling a mixer fader down and back up

##### With `pause <clip>` (phase frozen)

```
drums_a: |1---2---3-[frozen]...[frozen]3---4---|
              ↑ pause          ↑ resume
                               resumes from beat 3
```

- The other clips keep advancing, so the phase relationship at the moment of `resume` depends on timing
- Phase against other clips **drifts** from the `pause` point (this is the intended behavior)
- Useful when you want to manually re-align timing, or freeze a specific clip for a solo-style expression

##### With `stop` / `play` (phase reset)

```
drums_a: |1---2---3-[stopped]  ...  1---2---3---4---|
              ↑ stop               ↑ play
                                   starts from beat 1
```

- Playback starts over from tick 0
- Use this when you want a clean slate

#### 10.4.5 When to use which

| What you want | Use |
|---|---|
| Silence this drum for a bit without breaking timing | `mute <clip>` |
| Freeze this drum and manually re-align it later | `pause <clip>` |
| Fully stop and start over | `stop` |
| Pause the whole song and resume where it left off | `pause` then `resume` |

---

### 10.5 MIDI Transport Message Emission (Start / Stop / Timing Clock)

To synchronize external sequencers and drum machines from lcvgc, `play` / `stop` emit the corresponding MIDI System Real-Time messages to every device declared with `transport = true` (Issue #50). While between `play` and `stop`, MIDI Timing Clock (`0xF8`) is also emitted at **24 PPQN** so that external gear can lock onto tempo (PR #88).

#### DSL command to byte mapping

| DSL command | Byte emitted | Name | When |
|---|---|---|---|
| `play <scene/session>` | `0xFA` | Start | Once on `play` evaluation |
| `stop` / `stop <scene>` / `stop <session>` | `0xFC` | Stop | Once on `stop` evaluation |
| (while playing between `play` and `stop`) | `0xF8` | Timing Clock | 24 PPQN (24 per beat) |

Continue (`0xFB`) for `pause` / `resume` and Song Position Pointer (`0xF2`) are out of scope for this section.

#### Meaning of the `transport` flag

The `transport` field on a `device` block (§1) controls whether transport messages (Start / Stop / Timing Clock) are sent to that device:

- `transport true` (or omitted): on `play` / `stop` evaluation, Start / Stop is sent to that device's sink; while playing, Timing Clock streams at 24 PPQN.
- `transport false`: no transport messages are ever sent (including Clock). Note and other regular events continue to be delivered.

#### Dispatch path

1. On successful `play` evaluation (the scene/session was built without errors), `MidiMessage::Start` is queued for every device whose `transport` flag is `true`. Failed evaluation (e.g., unknown scene/session) queues nothing.
2. On `stop` evaluation, `MidiMessage::Stop` is queued for every device whose `transport` flag is `true`, regardless of whether the optional name argument matched the active scene/session.
3. At the top of every `PlaybackDriver::step_once`, when `active_scene` is `Some` and `Clock::is_clock_tick(current_tick)` is true, `MidiMessage::Clock` is queued for every `transport = true` device. Tick 0 satisfies the predicate, so the first step after `play` emits Start and the first Clock together — meeting the MIDI spec requirement that the first Clock marks beat 0.
4. The queue is drained and dispatched to the matching `MidiSink` keyed by device name. Queue entries whose device name is not in the sink map are logged as a warning and dropped — the engine never halts because of routing misses.
5. Start is sent before any regular events scheduled at the same tick. Stop is dispatched alongside AllNotesOff as part of the stop-side cleanup path. Clock rides on the same dispatch phase as Start.

#### Timing Clock period

- The number of internal ticks per Timing Clock is `internal PPQ ÷ 24` (`Clock::clock_period_ticks()`).
- With the default PPQ of 480, the period is 20 ticks/clock. At BPM=120 that is roughly 20.83 ms between clocks.
- If the internal PPQ is not a multiple of 24, `clock_period_ticks()` returns `0` and Clock emission is disabled. The default PPQ values (480, 96, 24, …) are all multiples of 24, so this is a non-issue in practice.
- Tempo changes only affect wall-clock time per beat (still 24 clocks per beat). The driver reads `clock_snapshot()` every step, so tempo updates are reflected immediately on the next step.

#### Backward compatibility

- Because `transport` defaults to `true`, existing DSLs from before PR #88 keep working unchanged: every registered device receives Start / Stop on `play` / `stop` and Timing Clock between them. To opt a device out, write `transport false` explicitly.

---

## 11. Error Handling

Basic principle: **Never stop the music.** All errors are "notify but do not affect playback."

### 11.1 eval Failure

The engine's internal state is not modified at all. Playback continues with the previous state. The error is only displayed in the Neovim eval result window.

### 11.2 Undefined References

If a scene references a clip name that has not been eval'd yet, only that slot is silent. Other clips still play. If that clip is eval'd later, it starts playing from the beginning of the next loop.

```
scene verse {
  drums_a          // Defined → plays
  bass_a           // Undefined → silent (not an error)
  lead_a           // Defined → plays
}
```

### 11.3 Deletion Operations

There is no delete operation. Only overwriting. To empty something, eval an empty clip.

### 11.4 Internal Engine Panics

Rust panics are caught, maintaining the MIDI clock and current playback state. A stack trace is output to the log.

### 11.5 MIDI Output Errors

If a MIDI port disappears (e.g., USB disconnection), output to that device is skipped while other devices continue playing. When the port returns, automatic reconnection is attempted.

### 11.6 Neovim Disconnection

The engine continues playback as-is. Restarting Neovim and reconnecting allows coding to continue from where it left off.

---

## 12. Grammar Rules Summary

- Each block (device, instrument, kit, clip, scene, session, tempo, play, stop, pause, resume, mute, unmute, include, var) can be independently parsed and eval'd
- Eval'ing a block with the same name overwrites it
- Overwriting a clip causes scenes using that clip to switch to the new content together on the next 4-bar grid boundary measured from the transport start (bounded to at most 4 bars even for long clips; 4/4 only for now)
- Overwriting a session takes effect from the next scene transition
- Exceeding bars results in truncation with a warning, not an error
- `>N` allows forced jumping to the beginning of a bar
- Lines with the same instrument name are concatenated (multi-line notation). The number of bars per line is unrestricted
- Comments use `//` to end of line, or `/* ... */` for block comments (nesting supported)
- Note names are all lowercase: `c c# db d d# eb e f f# gb g g# ab a a# bb b`
- Sharps can also be written in the `s` form (`cs`=`c#`, `ds`=`d#`, `fs`=`f#`, `gs`=`g#`, `as`=`a#`). `csus4` is C sus4; C# sus4 is `cssus4` / `c#sus4`
- A scale is written as a single `<root>_<scale type>` word (`scale c_minor`, `[scale cs_dorian]`)
- Octave and duration for pitched instruments carry over from the previous value (defaults at clip start are o4, :4). Maintained across lines
- The clip options `[>>]` / `[<<]` transpose the whole clip in octave steps (accumulative, pitched clips only, out-of-range is a compile error)
- Both single notes and chord names use a unified 3-section format with `:` separators (`c:3:8`, `cm7:4:2`). `::` omits octave and changes only duration (`c::8`, `cm7::1`)
- `/` is reserved for future slash chords (chord inversions with a specified bass note)
- The chord name suffixes `Maj` and `M` have the same meaning (aliases)
- Within chords, the first note's octave becomes the reference; subsequent ones can be omitted
- Drum step sequencer notation and pitched instrument notation are not mixed within a clip (determined by whether a kit is used)
- Gate ratios (gate_normal / gate_staccato) can be set per instrument. Per-note control is available via staccato `'` and direct gate specification `gN`
- If the Gate Off period is less than 5ms, a minimum of 5ms is enforced (except for gate_normal: 100 legato)
- Velocity on a pitched note defaults to 100; `vN` (N = 0–127) on a note overrides the per-note Note On velocity. The articulation/velocity suffix modifiers `'` / `gN` / `vN` are order-independent and each may appear at most once; `'` and `gN` are mutually exclusive. Dotted `.` is bound to the duration field and stays adjacent to it
- An arpeggio is `chord:duration arp(direction:step)`. The chord's duration is the total length and the step is the length of each note; the sequence loops until the total is filled (`cm7:4:4 arp(up:32)`). `random` never plays the same pitch twice in a row
- CC automation uses step mode (1 step = a 16th note) and time-based + interpolation mode (`@bar.beat`, `-` for linear, `-exp` for exponential curve)
- `var name = value` defines variables; referenced without `$`. Variable lookup takes priority; if not found, treated as a literal
- Scope is two-level: global (top-level) and block (inside `{}`). Inner scope takes priority
- Includes are only allowed at the top of the file. An include after a non-include block results in an error
- The `port` value in `device` and the file path in `include` do not require quotes. `port` reads up to `}`, and `include` reads up to the end of the line
- Global variables from included files are merged into the caller. Name conflicts are resolved by last-eval-wins
- Duplicate includes of the same file are silently skipped
- Time signature is specified per clip (default is 4/4 if omitted)
- Scale is a global setting + can be overridden per clip (hint information for LSP completion, does not affect playback)
- Tempo is a global setting + can have change specifications within scenes
- `pause` / `resume` act on the whole playback with no arguments, on the whole playback (only on match) with a scene/session name, and on a single clip with a clip name. `pause <clip>` freezes the tick while preserving phase — an operation independent of `stop` / `mute` (§10.4)
- On `pause` / `resume` name mismatch, the result is a no-op plus `PausedNoop` / `ResumedNoop`. The LSP raises a Warning up front
- `mute <clip>` / `unmute <clip>` are clip-only commands; scene/session names are not accepted. They control sound output while the tick keeps advancing, preserving the phase (§10.3.2, §10.4)
- On `mute` / `unmute` name mismatch, the result is a no-op plus `MutedNoop` / `UnmutedNoop`. The LSP raises a Warning for unknown clip names
- `stop <clip>` has been **removed** (the former behavior moved to `mute <clip>`). `stop <name>` now accepts only scene / session names
- All errors do not stop playback. Notification only
