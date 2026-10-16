# Implementation Details

CodeBeats is a CLI that reads global keyboard state and synthesizes a note for each key press in real time.

## Architecture

`main.rs` (clap CLI) or `tui.rs` → `CodeBeatsEngine` (`lib.rs`) → `AudioState` (`audio_engine.rs`) → cpal output stream.

| Module | Role |
|---|---|
| `lib.rs` | Engine: opens the audio stream, polls the keyboard, turns key presses into notes |
| `tui.rs` | Default front end (ratatui): full-screen oscilloscope and a one-line settings bar; part of the binary, not the library |
| `audio_engine.rs` | `AudioState`: active notes, ADSR envelopes, rate limiter, sample playback, mixing |
| `waveforms.rs` | `Waveform` enum: per-waveform sample generation and ADSR parameters |
| `keyboard_mapping.rs` | Physical key → `VirtualKeycode` (handles Shift), note name → frequency |
| `keyboard_config.rs` | JSON config format |
| `embedded_configs.rs` | All configs and the WAV effect, compiled in with `include_str!` / `include_bytes!` |
| `audio_samples.rs` | WAV decoding and playback |
| `sequence_detector.rs` | Easter egg sequence detection |

## Input

- `DeviceState::checked_new()` is used instead of `new()`, which panics on macOS without Accessibility permission and on Linux without an X11 display; the engine returns a platform-specific hint instead. The keyboard is checked before audio so the macOS permission prompt comes first.
- `device_query` has no key events, so the engine polls `get_keys()` every 10 ms and diffs against the previous set to find presses and releases.
- `KeyboardStateTracker` maps a physical key to a `VirtualKeycode`: `Physical(Keycode)` looked up as `format!("{:?}", keycode)` (e.g. `"R"`, `"Key1"`), or `Shifted(name)` when Shift is held on a digit/symbol (e.g. `"Exclamation"`, `"LeftBrace"`). The virtual key chosen on press is remembered so the release stops the same note.

## Front Ends

- The TUI opens unless `--plain`/`--verbose` is given or stdout isn't a terminal.
- `process_input()` polls once and returns `NoteEvent`s; the plain loop prints them with `--verbose`, the TUI only uses `EasterEgg` to show a message in the bar.
- `scope()` returns the last 4096 output samples, a ring buffer written by the audio callback. The oscilloscope shows ~1200 samples starting at a rising zero crossing so periodic waves hold still, with a smoothed auto range. Colors are ANSI (green, dark gray, reverse video) so they follow the terminal theme. The TUI redraws about every 16 ms.
- Both run the engine on the main thread: the TUI's 10 ms `event::poll` timeout is also the keyboard polling interval, so there are no extra threads (`cpal::Stream` isn't `Send` on macOS anyway).
- `set_waveform` / `set_volume` affect notes started afterwards; `set_keyboard_config` swaps the mapping. Releases always stop the note by key id, so a key held across a language switch still stops.
- Keys pressed in the TUI are also seen by `device_query` and play notes.

## Audio

- The audio callback and the input loop share `AudioState` through `Arc<Mutex<_>>`.
- One sample is generated per frame and written to every channel; time advances by `1 / sample_rate` per frame.
- Each note has an ADSR envelope from `Waveform::adsr()`. Notes are keyed by virtual key name; releasing the key starts the release phase, and the note is removed when the envelope reaches 0.
- **Rate limiting:** each press of the same key within 500 ms multiplies its volume by 0.7.
- **Hold decay:** a held note fades in steps (1.0 → 0.1 over 5 s), interpolated slowly to avoid clicks.
- **Mixing:** all notes and sample playbacks are summed, then soft-clipped with `tanh`.

## Configuration

```json
{
  "version": "2.0",
  "description": "Language description",
  "waveform": "electronic",
  "mappings": {
    "KeyName": { "note": "C4", "volume": 0.3, "description": "Why this key gets this note" }
  }
}
```

- Notes use a single-digit octave with `#` or `b` (`C4`, `F#5`, `Bb3`). `test_all_configs_are_valid` checks every embedded config: known key names, parseable notes, at most 1000Hz, volume 0–1.
- Keys are read by physical position, so non-US characters (ñ, ü, ß) can't be mapped separately. macOS reports Option as `LOption`/`ROption`; configs map them the same as `LAlt`/`RAlt`.
- Waveform priority: `--waveform` > config `waveform` > `electronic`.
- A new config file must be registered in `embedded_configs.rs`. The name `general` maps to `general_programming_language.json` and is the default.
- Musical choices per language (scales, frequency limits) are in `language_configs/DESIGN_CHOICES.md`.

## Fart Sample

- `effects/fart-quick-short.wav` is embedded and decoded once (any sample rate, stereo is mixed to mono).
- Playback position is `elapsed seconds × the file's sample rate`, with linear interpolation, so speed is independent of the device rate.
- With the `fart` waveform each key press plays the sample; if it failed to load, the synthesized `fart` waveform is used instead.

## Easter Egg

- `SequenceDetector` keeps the last 50 letter keys (other keys are ignored) and fires when they end with `oppokokoppokosuttenten`.
- After firing it won't fire again until another sequence-length of letters has been typed.
- It plays the fart sample at volume 0.7 regardless of the current waveform.
