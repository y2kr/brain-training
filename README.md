![Brain Training](assets/screenshot.png)

A native cross-platform (Linux & macOS) Rust desktop application built with Rune for practicing Raven's Progressive Matrices using legitimate, human-validated open-science datasets (Sandia Progressive Matrices and MaRs-IB, plus local ICAR/custom pack import). It features an untimed Learn Mode with progressive hints, row/column/diagonal visual guides, and side-by-side distractor feedback, alongside a timed Test Mode with APM-style exam presets, human-normed scoring benchmarks, and SQLite mastery analytics.

## Building & Running

Requires Rust (stable, edition 2024). Platform backends are selected automatically via `Cargo.toml` target dependencies:
- **macOS:** Native Apple Metal backend (`metal-backend` + `wgpu-metal-fallback`), standard macOS menus (`macos-standard-menus`), and AppKit file dialogs.
- **Linux:** X11/Wayland backend (`x11`) and `xdg-portal` file dialogs.

```bash
# Run directly (macOS or Linux)
cargo run --release
```

### macOS `.app` Bundle

To package a standalone `dist/Brain Training.app` bundle (with `.icns` icon and `Info.plist`):

```bash
./scripts/bundle-macos.sh
```

Options:
- `--icon <id>` — pick an icon from `assets/icons/` (default: `brain_6_mono`)
- `--install` — copy `Brain Training.app` into `/Applications`
- `--skip-build` — reuse an existing `target/release/matrix_test` binary

### Data Location

Downloaded question banks and SQLite progress (`progress.db`) are stored in the OS standard local data directory:
- **macOS:** `~/Library/Application Support/matrix_test/`
- **Linux:** `~/.local/share/matrix_test/`
