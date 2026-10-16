# CodeBeats 🎵

Transform your typing into music. Every keystroke becomes a note, creating melodies while you code or write.

## Features

**8 Waveforms:**
- `natural` - Piano with harmonics and vibrato
- `electronic` - Clean sine wave
- `cyberpunk` - Blade Runner 2049 style analog synthesizer
- `saw` - Bright sawtooth wave for electronic music
- `square` - Retro 8-bit square wave
- `triangle` - Smooth triangular wave
- `fart` - Realistic fart sound 💨
- `bass` - Deep bass with rich low frequencies

**24 Language Configurations:**
- **Programming languages:** C, C++, C#, Go, Rust, Python, JavaScript, TypeScript, Java, Kotlin, Swift, PHP, Ruby, Clojure, Haskell, Scheme, Emacs Lisp, plus a general programming config (the default)
- **Human languages:** English, Chinese, Japanese, Spanish, French, German

Each configuration maps keys to notes based on letter and keyword frequency in that language, and picks a default waveform. Shifted symbols (`!`, `@`, `{`, …) have their own notes.

All configurations and sound effects are compiled into the binary, so it runs without extra files.

## Easter Egg 🥚

Type `oppokokoppokosuttenten` for a special fart sound effect!

## Build Requirements

- Rust (edition 2024)
- **macOS:** the terminal running CodeBeats needs Accessibility permission (System Settings → Privacy & Security → Accessibility); restart the terminal after granting it
- **Linux:** install `libasound2-dev`, `libx11-dev` and `pkg-config`. Keyboard reading needs an X11 session; it does not work on Wayland-only, SSH or console sessions
- **Windows:** no extra setup

Only macOS has been tested. If something is missing at startup, CodeBeats prints what went wrong and how to fix it.

## Usage

```bash
# Run with default settings (general config)
cargo run

# Pick a language config and waveform
cargo run -- --language rust --waveform cyberpunk --volume 0.7

# Show every key press and its note
cargo run -- --language python --verbose

# List available options
cargo run -- list-configs
cargo run -- list-waveforms
```

`--waveform` overrides the config's default waveform. Press Ctrl+C to exit.

## License

GPL-3.0
