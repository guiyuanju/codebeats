# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

CodeBeats turns keystrokes into notes: it polls global keyboard state and synthesizes audio in real time. Rust (edition 2024), a library plus a single `codebeats` CLI binary.

## Commands

```bash
cargo build
cargo run -- --language rust --waveform cyberpunk --volume 0.7 --verbose
cargo run -- list-configs        # also: list-waveforms, version
cargo test                       # unit tests live in-module (#[cfg(test)])
cargo test test_embedded_fart_audio_data   # single test by name
```

`--language` takes a config *name* (`rust`, `general`), not a file name. On macOS the terminal needs Accessibility/Input Monitoring permission for `device_query` to see keys.

## Repo rules (from `.rules`)

- Prefer simple code; no complex structures or premature optimization.
- User-facing description/features/usage go in `README.md`; implementation details go in `IMPLEMENTATION.md`. Don't create other .md files — append, and summarize if they grow too long.

## Docs are partly stale

The GUI (`src/gui.rs`, egui), `build_macos_app.sh`, `build_package`, `CodeBeats.app` and the subcommands `run` / `validate-config` / `test-audio` were removed in the latest commits, but README.md and IMPLEMENTATION.md still describe them. The language section of IMPLEMENTATION.md also mentions waveforms (guitar, FM, Moog…) that don't exist. Trust the code; fix the docs when touching related areas.

## Architecture

Flow: `main.rs` (clap) → `CodeBeatsEngine` in `lib.rs` → `AudioState` in `audio_engine.rs` → cpal output stream.

- **Input loop** (`lib.rs` `process_input` / `run_blocking`): polls `DeviceState::get_keys()` every 10 ms and diffs against the previous set; there are no OS key events. `KeyboardStateTracker` (`keyboard_mapping.rs`) turns physical keys into a `VirtualKeycode`: either `Physical(Keycode)` (config key = `format!("{:?}", keycode)`, e.g. `"R"`, `"Key1"`) or `Shifted(name)` for Shift+digit/symbol (e.g. `"Exclamation"`, `"At"`). Config JSON keys must match these strings.
- **Audio** (`audio_engine.rs`): `AudioState` is shared as `Arc<Mutex<_>>` between the input loop and the cpal callback. It holds the polyphonic voices with per-voice ADSR and a rate limiter that scales volume by 0.7^n for rapid repeats of the same key.
- **Waveforms** (`waveforms.rs`): `Waveform` enum with per-variant `generate_sample` and `get_adsr_params`, plus `FromStr` and `get_all_waveforms()`. Adding a waveform also means updating the hardcoded list in `main.rs` `list_waveforms()`.
- **Configs are compiled in** (`embedded_configs.rs`): every `language_configs/*.json` is `include_str!`'d into a name→JSON map, and `effects/fart-quick-short.wav` is `include_bytes!`'d. A new JSON file does nothing until it's registered there. The config name `general` maps to `general_programming_language.json` and is the fallback config.
- **Config format** (`keyboard_config.rs`): `{version, description, waveform?, mappings: {KeyName: {note, volume, description}}}`. Waveform priority is CLI `--waveform` > config `waveform` > `electronic`. Notes are parsed to frequencies by `get_frequency_from_note` in `keyboard_mapping.rs`. The musical reasoning behind the mappings is in `language_configs/DESIGN_CHOICES.md`.
- **Easter egg** (`sequence_detector.rs`): a sliding buffer over typed keys; `oppokokoppokosuttenten` plays the embedded WAV sample (`audio_samples.rs` handles WAV decode and resampling).
