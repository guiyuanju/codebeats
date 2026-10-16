# CodeBeats 🎵

Turn your typing into music: every key you press plays a note.

## Quick Start

```bash
cargo run                                    # opens the TUI
cargo run -- --language rust --waveform saw  # start with a language and sound
```

The TUI is a live oscilloscope of what you play, with a one-line settings bar. ←→ picks a setting, ↑↓ changes it, `q` quits. Keep typing in any app — every key plays.

Use `--plain` for a plain terminal mode without the TUI (Ctrl+C to stop).

## Options

| Option | Default | Description |
|---|---|---|
| `-l, --language` | `general` | Key-to-note mapping, tuned for a language |
| `-w, --waveform` | from config | Sound of the notes |
| `-v, --volume` | `1.0` | Volume, 0.0–1.0 |
| `--plain` | off | No TUI; also used automatically when output isn't a terminal |
| `--verbose` | off | Print each key and its note (implies `--plain`) |

Run `cargo run -- list-configs` or `cargo run -- list-waveforms` to see the choices.

- **Languages:** C, C++, C#, Go, Rust, Python, JavaScript, TypeScript, Java, Kotlin, Swift, PHP, Ruby, Clojure, Haskell, Scheme, Emacs Lisp, English, Chinese, Japanese, Spanish, French, German, and `general` for any code.
- **Waveforms:** `natural` (piano), `electronic` (sine), `cyberpunk` (analog synth), `saw`, `square` (8-bit), `triangle`, `bass`, `fart` 💨

## Platform Setup

- **macOS:** give your terminal Accessibility permission (System Settings → Privacy & Security → Accessibility), then restart it.
- **Linux:** install `libasound2-dev`, `libx11-dev` and `pkg-config`. Needs an X11 session; Wayland isn't supported.
- **Windows:** nothing extra.

Only tested on macOS. If something's missing, CodeBeats tells you what to fix.

## Easter Egg 🥚

Type `oppokokoppokosuttenten`.

## License

GPL-3.0
