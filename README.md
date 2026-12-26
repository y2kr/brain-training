![Brain Training](assets/screenshot.png)

A native cross-platform (macOS & Linux) Rust desktop cognitive trainer built with Rune using peer-reviewed, open-science human-normed datasets and validated reasoning paradigms.

## Cognitive Domains & Open-Science Banks

**Instant-ready built-in banks (work immediately after cloning):**
- **Compound Remote Associates (RAT-144)** — Bowden & Jung-Beeman (2003) 144 normed 3-word English insight problems with progressive hints and compound-word breakdowns.
- **CCOBRA 64 Canonical Syllogisms** — Khemlani & Johnson-Laird (2012) / Ragni (2016) empirical human norms across all 64 Aristotelian forms with visual Euler/Venn diagrams.
- **Rationality, CRT & Bayesian Traps** — Cognitive Reflection Test (CRT / CRT-2 / Toplak), Berlin Numeracy, Wason Selection, Monty Hall, Simpson's Paradox, and Bayesian base-rate problems with visual natural-frequency trees.
- **Wason 2-4-6 Scientific Discovery Lab** — Interactive hypothesis-testing lab with free triple probing, confirmation vs. falsification tracking, and diagnostic edge-case verification.
- **Tower of London** — Shallice (1982) / Krikorian (1994) 12 normed 3-ball planning puzzles plus 4-ball BFS-optimal procedural levels with shortest-path replay.

**1-click downloadable open-science banks (via Banks tab → "Download All Missing Banks"):**
- **ARC-AGI Grid Induction** (`fchollet/ARC-AGI`, ~1.5 MB) — Interactive 10-color grid painter with resize, copy-input, undo, and cell-by-cell solution diff.
- **3D Mental Rotation** (Ganis & Kievit, 2015, ~30 MB) — 384 normed 3D Shepard-Metzler block pairs across 0°/50°/100°/150° disparities with N=54 RT & accuracy norms.
- **Sandia Progressive Matrices** (Matzen et al., 2010, ~11.5 MB) — 800+ Raven-like 3×3 matrices.
- **MaRs-IB** (Chierchia et al., 2019, ~15 MB) — 240 normed matrices across 3 parallel test forms.
- Plus local **ICAR / custom pack** `.zip` or folder import.

## Features

- **Daily Brain Mix** — 1-click cross-domain workout rotating across installed domains.
- **Adaptive Flow Zone** — Dynamically targets the ~70–80% success zone from rolling performance.
- **Timed Batteries** — Cognitive Decathlon (mixed), Rationality & Logic Battery, RAT Insight Challenge, 3D Spatial Rotation Sprint, APM-Style Matrix Exam, MaRs-IB Sprint, and Custom Exams.
- **Cross-Domain SQLite Analytics** — Per-domain and per-skill accuracy, response time vs. human norms, and weakest-skill drill launchers.

## Building & Running

Requires Rust (stable, edition 2024). Platform backends are selected automatically via `Cargo.toml` target dependencies:
- **macOS:** Native Apple Metal backend (`metal-backend` + `wgpu-metal-fallback`), standard macOS menus (`macos-standard-menus`), integrated titlebar traffic-light insets, and AppKit file dialogs.
- **Linux:** X11/Wayland backend (`x11`) and `xdg-portal` file dialogs.

```bash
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

Downloaded question banks and SQLite progress (`progress.db`) are stored in the OS standard local data directory (existing `matrix_test/` data is automatically migrated on first launch):
- **macOS:** `~/Library/Application Support/brain_training/`
- **Linux:** `~/.local/share/brain_training/`
