use std::{env, error::Error, fs};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

const UP: u8 = 1;
const DOWN: u8 = 2;
const LEFT: u8 = 4;
const RIGHT: u8 = 8;

/// Direction, step (dx, dy) and the opposite direction.
const DIRECTIONS: [(u8, isize, isize, u8); 4] = [
    (UP, 0, -1, DOWN),
    (DOWN, 0, 1, UP),
    (LEFT, -1, 0, RIGHT),
    (RIGHT, 1, 0, LEFT),
];

struct Shape {
    symbol: char,
    connects: u8,
    print_time: usize,
}

const fn shape(symbol: char, connects: u8, print_time: usize) -> Shape {
    Shape { symbol, connects, print_time }
}

const SHAPES: [Shape; 6] = [
    shape('|', UP | DOWN, 2),
    shape('-', LEFT | RIGHT, 3),
    shape('F', DOWN | RIGHT, 5),
    shape('7', DOWN | LEFT, 7),
    shape('L', UP | RIGHT, 11),
    shape('J', UP | LEFT, 13),
];

/// The shapes a tile can still have, as a set of bits (bit i is `SHAPES[i]`).
/// An obstruction has no shapes at all.
type Options = u8;
const ALL_SHAPES: Options = (1 << SHAPES.len()) - 1;

/// The options that connect in one direction.
fn connecting(direction: u8) -> Options {
    (0..SHAPES.len())
        .filter(|&i| SHAPES[i].connects & direction != 0)
        .fold(0, |options, i| options | (1 << i))
}

#[derive(Clone)]
struct Board {
    width: usize,
    height: usize,
    tiles: Vec<Options>,
}

fn parse(input: &str) -> Result<Board> {
    let lines: Vec<&str> = input.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let height = lines.len();
    let width = lines.first().map_or(0, |line| line.chars().count());
    if lines.iter().any(|line| line.chars().count() != width) {
        return Err("board rows have different lengths".into());
    }

    let tiles = lines
        .iter()
        .flat_map(|line| line.chars())
        .map(|c| match c {
            '#' => Ok(0),
            '.' => Ok(ALL_SHAPES),
            _ => SHAPES
                .iter()
                .position(|shape| shape.symbol == c)
                .map(|i| 1 << i)
                .ok_or_else(|| format!("unknown tile {c:?}")),
        })
        .collect::<std::result::Result<_, _>>()?;
    Ok(Board { width, height, tiles })
}

impl Board {
    fn neighbour(&self, index: usize, dx: isize, dy: isize) -> Option<usize> {
        let x = (index % self.width).checked_add_signed(dx)?;
        let y = (index / self.width).checked_add_signed(dy)?;
        (x < self.width && y < self.height).then_some(y * self.width + x)
    }

    /// The shape of a tile, if only one is left.
    fn known(&self, index: usize) -> Option<&'static Shape> {
        let options = self.tiles[index];
        (options.count_ones() == 1).then(|| &SHAPES[options.trailing_zeros() as usize])
    }

    /// Total print time of all tiles with a known shape.
    fn print_time(&self) -> usize {
        (0..self.tiles.len())
            .filter_map(|index| {
                let factor = 1 + index / self.width + 1000 * (index % self.width);
                self.known(index).map(|shape| shape.print_time * factor)
            })
            .sum()
    }
}

/// The board cannot be repaired from the current state.
#[derive(Debug)]
struct Contradiction;

/// One reversible change: what an entry was before it was overwritten.
enum Change {
    Options(usize, Options),
    Joined(usize, u8),
    OtherEnd(usize, usize),
    Join,
}

/// Deduces shapes, and can take deductions back to try something else.
struct Solver {
    board: Board,
    /// Neighbours per tile, in the order of `DIRECTIONS`.
    neighbours: Vec<[Option<usize>; 4]>,
    /// `DIRECTIONS` with the options that connect that way and the opposite way.
    connecting: [(u8, u8, Options, Options); 4],
    /// If set, all traces must form one closed loop.
    single_loop: bool,
    /// Number of traces, which is also the number of joins in a single loop.
    traces: usize,
    /// Directions in which each tile has been joined to its neighbour.
    joined: Vec<u8>,
    joins: usize,
    /// For the two ends of every path of joined tiles: the opposite end.
    other_end: Vec<usize>,
    /// Tiles whose neighbours must be checked again.
    queue: Vec<usize>,
    history: Vec<Change>,
}

impl Solver {
    fn new(board: &Board, single_loop: bool) -> Self {
        let tiles = board.tiles.len();
        Self {
            neighbours: (0..tiles)
                .map(|i| DIRECTIONS.map(|(_, dx, dy, _)| board.neighbour(i, dx, dy)))
                .collect(),
            connecting: DIRECTIONS.map(|(d, _, _, o)| (d, o, connecting(d), connecting(o))),
            single_loop,
            traces: board.tiles.iter().filter(|&&options| options != 0).count(),
            joined: vec![0; tiles],
            joins: 0,
            other_end: (0..tiles).collect(),
            queue: (0..tiles).collect(),
            history: Vec::new(),
            board: board.clone(),
        }
    }

    fn undo_to(&mut self, length: usize) {
        self.queue.clear();
        for change in self.history.drain(length..).rev() {
            match change {
                Change::Options(i, old) => self.board.tiles[i] = old,
                Change::Joined(i, old) => self.joined[i] = old,
                Change::OtherEnd(i, old) => self.other_end[i] = old,
                Change::Join => self.joins -= 1,
            }
        }
    }

    /// Keeps only the given options for a tile.
    fn restrict(&mut self, index: usize, allowed: Options) -> std::result::Result<(), Contradiction> {
        let before = self.board.tiles[index];
        let after = before & allowed;
        if after != before {
            if after == 0 {
                return Err(Contradiction);
            }
            self.history.push(Change::Options(index, before));
            self.board.tiles[index] = after;
            self.queue.push(index);
        }
        Ok(())
    }

    /// Removes shapes that cannot fit until nothing changes any more.
    ///
    /// Two neighbours must agree: either both connect to each other or neither
    /// does. The board edge and obstructions never connect.
    fn deduce(&mut self) -> std::result::Result<(), Contradiction> {
        while let Some(index) = self.queue.pop() {
            if self.board.tiles[index] == 0 {
                // An obstruction: nothing next to it can connect to it.
                for side in 0..4 {
                    let (_, _, _, back) = self.connecting[side];
                    if let Some(next) = self.neighbours[index][side] {
                        if self.board.tiles[next] != 0 {
                            self.restrict(next, !back)?;
                        }
                    }
                }
                continue;
            }

            for side in 0..4 {
                let (direction, opposite, forth, back) = self.connecting[side];
                let options = self.board.tiles[index];
                let next = self.neighbours[index][side].filter(|&n| self.board.tiles[n] != 0);
                let Some(next) = next else {
                    self.restrict(index, !forth)?;
                    continue;
                };
                if options & forth == 0 {
                    self.restrict(next, !back)?;
                } else if options & !forth == 0 {
                    self.restrict(next, back)?;
                    if self.single_loop && self.joined[index] & direction == 0 {
                        self.join(index, direction, next, opposite)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// Records that two neighbours connect, and keeps the loop from closing
    /// before every trace is part of it.
    fn join(&mut self, a: usize, to_b: u8, b: usize, to_a: u8) -> std::result::Result<(), Contradiction> {
        for (tile, direction) in [(a, to_b), (b, to_a)] {
            self.history.push(Change::Joined(tile, self.joined[tile]));
            self.joined[tile] |= direction;
        }
        self.history.push(Change::Join);
        self.joins += 1;

        let (start, end) = (self.other_end[a], self.other_end[b]);
        if start == b {
            // The path from a to b is now a loop. It must be the whole board.
            return if self.joins == self.traces { Ok(()) } else { Err(Contradiction) };
        }
        for (tile, other) in [(start, end), (end, start)] {
            self.history.push(Change::OtherEnd(tile, self.other_end[tile]));
            self.other_end[tile] = other;
        }

        // If the two ends are neighbours, connecting them closes the loop.
        if self.joins + 1 < self.traces {
            for side in 0..4 {
                let (direction, _, forth, _) = self.connecting[side];
                let adjacent = self.neighbours[start][side] == Some(end);
                if adjacent && self.joined[start] & direction == 0 {
                    self.restrict(start, !forth)?;
                }
            }
        }
        Ok(())
    }

    /// Tries every remaining option of every tile, and removes those that lead
    /// to a contradiction. Repeats this until it removes nothing.
    fn eliminate(&mut self) -> std::result::Result<(), Contradiction> {
        self.deduce()?;
        loop {
            let mut changed = false;
            for index in 0..self.board.tiles.len() {
                for option in (0..SHAPES.len()).map(|i| 1 << i) {
                    let options = self.board.tiles[index];
                    if options.count_ones() < 2 || options & option == 0 {
                        continue;
                    }
                    let checkpoint = self.history.len();
                    let possible = self.restrict(index, option).and_then(|()| self.deduce()).is_ok();
                    self.undo_to(checkpoint);
                    if !possible {
                        self.restrict(index, !option)?;
                        self.deduce()?;
                        changed = true;
                    }
                }
            }
            if !changed {
                return Ok(());
            }
        }
    }

    /// Finds a complete solution, guessing only when elimination gets stuck.
    fn solve(&mut self) -> std::result::Result<(), Contradiction> {
        self.eliminate()?;
        let tiles = &self.board.tiles;
        let undecided = (0..tiles.len())
            .filter(|&i| tiles[i].count_ones() > 1)
            .min_by_key(|&i| tiles[i].count_ones());
        let Some(index) = undecided else {
            return Ok(());
        };

        let options = self.board.tiles[index];
        for option in (0..SHAPES.len()).map(|i| 1 << i).filter(|o| options & o != 0) {
            let checkpoint = self.history.len();
            if self.restrict(index, option).and_then(|()| self.solve()).is_ok() {
                return Ok(());
            }
            self.undo_to(checkpoint);
        }
        Err(Contradiction)
    }
}

/// Print time of every trace that is undamaged or can be deduced from its
/// neighbours alone.
fn part1(board: &Board) -> Result<usize> {
    let mut solver = Solver::new(board, false);
    solver.deduce().map_err(|_| "the traces on this board do not fit together")?;
    Ok(solver.board.print_time())
}

/// Print time of the board once all traces form a single closed loop.
fn part2(board: &Board) -> Result<usize> {
    let mut solver = Solver::new(board, true);
    solver.solve().map_err(|_| "the traces cannot form a single loop")?;
    Ok(solver.board.print_time())
}

fn main() -> Result<()> {
    let path = env::args().nth(1).unwrap_or_else(|| "input.txt".into());
    let input = fs::read_to_string(&path).map_err(|e| format!("cannot read {path}: {e}"))?;
    let board = parse(&input)?;
    println!("Part 1: {}", part1(&board)?);
    println!("Part 2: {}", part2(&board)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SMALL: &str = "...#..\n......\nF...F.\nL..7..\n......\n...#..";
    const SMALL_DEDUCED: &str = "F-7#F7\nL.....\nF..JF.\nL..7..\nF.....\nL-J#LJ";
    const TINY: &str = "F-7\n|#|\nL-J";
    const LARGE: &str = "..........\n.|.F..|...\n..|....-..\n...L.F-..J\nL...#...-.\n\
                         .....-...|\n..7#L..|..\n|.........\n..||..-.-.\n..........";
    const LARGE_DEDUCED: &str = "F7F-.....7\n|||F..|L..\n..||FJL-..\n...LJF-..J\nL..7#L..-7\n\
                                 F..JF-.F7|\n|F7#L..|||\n|||F...JLJ\n||||..---7\nLJLJL----J";

    const SMALL_REPAIRED: &str = "F-7#F7\nL7|FJ|\nFJLJFJ\nL7F7L7\nFJ|L7|\nL-J#LJ";
    const LARGE_REPAIRED: &str = "F7F-7F7F-7\n|||FJ||L7|\n||||FJL-J|\n|LJLJF---J\nL--7#L---7\n\
                                  F--JF-7F7|\n|F7#L7||||\n|||F7|LJLJ\n|||||L---7\nLJLJL----J";

    fn draw(board: &Board) -> String {
        let symbol = |i| match board.tiles[i] {
            0 => '#',
            _ => board.known(i).map_or('.', |shape| shape.symbol),
        };
        (0..board.height)
            .map(|y| (0..board.width).map(|x| symbol(y * board.width + x)).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn examples_part1() {
        for (input, expected) in [(SMALL, 290_521), (TINY, 50_104), (LARGE, 1_853_455)] {
            assert_eq!(part1(&parse(input).unwrap()).unwrap(), expected, "\n{input}");
        }
    }

    #[test]
    fn examples_deduced_boards() {
        for (input, expected) in [(SMALL, SMALL_DEDUCED), (LARGE, LARGE_DEDUCED)] {
            let mut solver = Solver::new(&parse(input).unwrap(), false);
            solver.deduce().unwrap();
            assert_eq!(draw(&solver.board), expected);
        }
    }

    #[test]
    fn examples_part2() {
        for (input, expected) in [(SMALL, 662_985), (TINY, 50_104), (LARGE, 2_663_193)] {
            assert_eq!(part2(&parse(input).unwrap()).unwrap(), expected, "\n{input}");
        }
    }

    #[test]
    fn examples_repaired_boards() {
        for (input, expected) in [(SMALL, SMALL_REPAIRED), (LARGE, LARGE_REPAIRED)] {
            let mut solver = Solver::new(&parse(input).unwrap(), true);
            solver.solve().unwrap();
            assert_eq!(draw(&solver.board), expected);
        }
    }

    #[test]
    fn rejects_two_loops() {
        let board = parse("F7F7\nLJLJ").unwrap();
        assert!(part1(&board).is_ok());
        assert!(part2(&board).is_err());
    }

    #[test]
    fn position_factor() {
        // Row 26, column 3: 13 * 2026 for a J.
        let mut tiles = vec![0; 26 * 3];
        tiles[77] = 1 << 5;
        let board = Board { width: 3, height: 26, tiles };
        assert_eq!(board.print_time(), 26_338);
    }

    #[test]
    fn rejects_bad_boards() {
        assert!(parse("F7\nL").is_err());
        assert!(parse("Fx").is_err());
        assert!(part1(&parse("F-\nLJ").unwrap()).is_err());
    }
}
