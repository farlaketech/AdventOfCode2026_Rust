# Advent of Code 2026 🎄

My solutions to [Advent of Code 2026](https://adventofcode.com/2026) in Rust: all 12 days, both parts.

- **No dependencies.** Every solution uses only the Rust standard library.
- **Tested.** Every day has unit tests based on the puzzle examples.
- **Clear errors.** Invalid input gives an error message instead of a panic or a wrong answer.

> ⚠️ **Spoilers:** the table below gives away how each puzzle is solved.

## Solutions

| Day | Puzzle | Approach |
|:---:|---|---|
| [01](day01/src/main.rs) | [Dusty Shed](https://adventofcode.com/2026/day/1) | Count IDs in a hash map and rank them |
| [02](day02/src/main.rs) | [Fulminating Farmland](https://adventofcode.com/2026/day/2) | Modular arithmetic; the greedy order is a sort |
| [03](day03/src/main.rs) | [Foggy Forest](https://adventofcode.com/2026/day/3) | Find each square once, from one side vector |
| [04](day04/src/main.rs) | [Perilous Pier](https://adventofcode.com/2026/day/4) | Smallest repeat length with unknown characters |
| [05](day05/src/main.rs) | [Rhythmic Factory](https://adventofcode.com/2026/day/5) | Breadth-first search over displayed values |
| [06](day06/src/main.rs) | [Obscured Airfield](https://adventofcode.com/2026/day/6) | Grid positions from distances to the corners |
| [07](day07/src/main.rs) | [Lava Flows](https://adventofcode.com/2026/day/7) | Repeated passes; Gaussian elimination modulo a prime |
| [08](day08/src/main.rs) | [Word Pass](https://adventofcode.com/2026/day/8) | Trace each letter back to the seed |
| [09](day09/src/main.rs) | [Peaceful Parlor](https://adventofcode.com/2026/day/9) | Constraint propagation with a single-loop rule |
| [10](day10/src/main.rs) | [Icy Expanse](https://adventofcode.com/2026/day/10) | Hungarian algorithm; A* guided by exact sub-solutions |
| [11](day11/src/main.rs) | [Sprawling Warehouse](https://adventofcode.com/2026/day/11) | Simulation; count starting values as ranges |
| [12](day12/src/main.rs) | [Unfathomable Workshop](https://adventofcode.com/2026/day/12) | Shortest routes, built up level by level |

## Favourite puzzles

**Day 9: one loop through 19,000 tiles.** Neighbouring tiles must agree on whether they connect. Adding one rule, that the loop may not close too early, was enough to fill in my whole 140 × 140 board without guessing.

**Day 10: twelve robots, one remote control.** Every instruction moves all robots at once, so a plain search runs out of memory. Solving small groups of robots exactly gives A* an estimate good enough to find the shortest solution quickly.

**Day 12: a map trillions of tiles wide.** The map is never built. The program finds the shortest routes through each room, then uses those to find the routes through rooms made of rooms, nine levels deep.

## Running a solution

You need [Rust](https://rustup.rs) 1.85 or newer. Each day is a separate Cargo project.

1. Save your own puzzle input as `input.txt` in the folder of that day, next to `Cargo.toml`.
2. Run the solution from that folder:

   ```sh
   cd day01
   cargo run --release
   ```

To use a different input file, pass its path:

```sh
cargo run --release -- path/to/input.txt
```

Use `--release`, because days 3 and 10 are a lot slower in a debug build.

## Running the tests

The tests don't need a puzzle input:

```sh
cd day01
cargo test
```

## Puzzle inputs

My puzzle inputs are not in this repository, because the author of Advent of Code [asks people not to share them](https://adventofcode.com/2026/about). Log in at [adventofcode.com](https://adventofcode.com/2026) to get your own.

## Credits

Advent of Code is created by [Eric Wastl](https://was.tl).
