# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

CodeBeats turns keystrokes into notes: it polls global keyboard state and synthesizes audio in real time. Rust (edition 2024), a library plus a single `codebeats` CLI binary. Architecture and audio details are in `IMPLEMENTATION.md`.

## Commands

```bash
cargo build
cargo run -- --language rust --waveform cyberpunk --volume 0.7   # TUI
cargo run -- --plain --verbose   # no TUI, print each key
cargo run -- list-configs        # also: list-waveforms, version
cargo test                       # unit tests live in-module (#[cfg(test)])
cargo test test_all_configs_are_valid   # single test by name
cargo fmt --check && cargo clippy
```

`--language` takes a config *name* (`rust`, `general`), not a file name. On macOS the terminal needs Accessibility/Input Monitoring permission for `device_query` to see keys. Audio changes can't be verified by tests; ask the user to listen.

## Repo rules (from `.rules`)

- Prefer simple code; no complex structures or premature optimization.
- User-facing description/features/usage go in `README.md`; implementation details go in `IMPLEMENTATION.md`. Don't create other .md files — append, and summarize if they grow too long.

## Pitfalls

- Configs are compiled in: a new `language_configs/*.json` does nothing until it's registered in `embedded_configs.rs`.
- Config keys must match `VirtualKeycode` strings: `format!("{:?}", Keycode)` (`"R"`, `"Key1"`) or `SHIFTED_KEYS` in `keyboard_mapping.rs` (`"Exclamation"`, `"LeftBrace"`). Mismatches are silently unmapped at runtime; `test_all_configs_are_valid` catches bad key names, unparseable notes (e.g. `E#5`), notes above 1000Hz and volumes outside 0–1.
- Keys are reported by physical position, and macOS reports Option as `LOption`/`ROption` (configs mirror them from `LAlt`/`RAlt`).
- Adding a waveform touches the enum, `generate_sample`, `adsr`, `FromStr`, `Display` and `get_all_waveforms` in `waveforms.rs`.
- The cpal callback must write one generated sample per frame (`chunks_mut(channels)`), not per sample, or pitch and timing double on stereo devices.
