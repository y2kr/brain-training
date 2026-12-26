# Brain Training

A desktop app for Mac and Linux filled with fun, genuinely thought-provoking puzzles backed by real cognitive science. Instead of repetitive minigames, every puzzle comes from published research in reasoning, insight, logic, and spatial thinking — paired with hints and clear visual explanations that show *why* the answer works.

![Learn Mode with Visual Explanations](assets/screenshot.png)

## What You Can Play

Over 250 puzzles are ready the moment you open the app, with thousands more available in one click:

- **Word Connections (Remote Associates)** — Given three seemingly unrelated words (like *cottage*, *swiss*, and *cake*), find the single word that links them all (*cheese*). Designed for satisfying "aha!" moments.
- **Logic & Probability Traps** — Classic brain teasers, syllogisms, and real-world probability puzzles that catch everyday mental shortcuts, explained with visual diagrams and easy-to-read number trees.
- **Visual Pattern Puzzles (Matrices & Grid Rules)** — Classic visual pattern grids (Sandia & MaRs-IB) plus interactive **ARC-AGI** puzzles where you paint the answer grid yourself to crack the hidden rule.
- **3D Mental Rotation** — Decide whether two rotated 3D block sculptures are the same object or mirror opposites, benchmarked against real human speed and accuracy.
- **Scientific Rule Discovery & Planning** — Probe hidden number rules by running your own mini-experiments (Wason 2-4-6), and solve colorful peg-and-ball planning puzzles (Tower of London) in the fewest possible moves.

![Interactive Tower of London Planning Board](assets/screenshot_planning.png)

## Why It's Fun to Use

- **Daily Brain Mix** — One click gives you a fresh 12-puzzle workout rotating across different styles of thinking so practice never feels repetitive.
- **Smart Difficulty ("Flow Zone")** — Automatically adjusts to keep puzzles right in that sweet spot: challenging enough to make you think, never frustratingly out of reach.
- **Learn at Your Own Pace** — Untimed practice with progressive hints, retry support, and visual breakdowns after every answer.
- **Timed Challenges & Progress** — Take quick mixed sprints or focused challenges, and see where you're strongest (and what to practice next) in **Analytics**.

![Timed Challenges](assets/screenshot_test.png)

## Getting Started

Works on **macOS** and **Linux** (requires [Rust](https://rustup.rs/) installed):

```bash
cargo run --release
```

On **macOS**, you can also create a standalone clickable app (`dist/Brain Training.app`):

```bash
./scripts/bundle-macos.sh
```

*(Add `--install` to copy it straight into your Applications folder.)*

### Unlocking Extra Puzzle Packs

Word connections, logic puzzles, probability traps, rule discovery, and planning boards work immediately. To add the visual image packs (ARC-AGI, 3D Mental Rotation, Sandia, and MaRs-IB), open the **Banks** tab inside the app and click **Download All Missing Banks**.
