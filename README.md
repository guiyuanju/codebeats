# CodeBeats 🎵

Turn your typing into music: every key you press plays a note.

## Quick Start

```bash
cargo run                                    # default config
cargo run -- --language rust --waveform saw  # pick a language and sound
cargo run -- tui                             # change settings while playing
```

Press Ctrl+C to stop. In the TUI, ↑↓ picks a setting, ←→ changes it, `q` quits; it also shows each key and its note.

## Options

| Option | Default | Description |
|---|---|---|
| `-l, --language` | `general` | Key-to-note mapping, tuned for a language |
| `-w, --waveform` | from config | Sound of the notes |
| `-v, --volume` | `1.0` | Volume, 0.0–1.0 |
| `--verbose` | off | Print each key and its note |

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
