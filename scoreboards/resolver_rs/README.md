Skia Scoreboard Resolver (Rust)
===============================

Hardware-accelerated Rust rewrite of the desktop ICPC scoreboard resolver using
[Skia](https://skia.org/) (`skia-safe` + `glutin` + `winit`) instead of
direct-mode OpenGL.

### Building & Running

```bash
cargo run --release --manifest-path scoreboards/resolver_rs/Cargo.toml -- \
  --file /path/to/contest.pb
```

Options:
- `--file` / `-f`: path to a saved `ClicsContainer` or legacy CLICS v1 `.pb` file
- `--groups` / `-g`: comma-separated group IDs or names (defaults to visible groups)
- `--no-compile-errors`: hide compile-error-only attempts

### Controls
- `Space` / `Enter`: advance resolution
- `Backspace` / `Left`: step back
- `Up` / `Down` / `PageUp` / `PageDown` / `Home` / `End` / Mouse wheel: scroll scoreboard
- `F` / `F11`: toggle fullscreen
- `Esc` / `Q`: quit
