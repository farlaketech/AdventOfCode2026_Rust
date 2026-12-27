use std::{env, error::Error, fs};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// Rectangular map; `true` marks a tree.
type Grid = Vec<Vec<bool>>;

fn parse(input: &str) -> Result<Grid> {
    let grid = input
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| {
            line.chars()
                .map(|c| match c {
                    '#' => Ok(true),
                    '.' => Ok(false),
                    _ => Err(format!("unknown map character {c:?}")),
                })
                .collect()
        })
        .collect::<std::result::Result<Grid, String>>()?;

    if grid.windows(2).any(|rows| rows[0].len() != rows[1].len()) {
        return Err("map rows have different lengths".into());
    }
    Ok(grid)
}

/// Counts grid-aligned squares with a tree on all four corners.
/// Each square is found exactly once, from its top-left corner.
fn part1(grid: &Grid) -> usize {
    let height = grid.len();
    let width = grid.first().map_or(0, Vec::len);
    let mut squares = 0;

    for y in 0..height {
        for x in (0..width).filter(|&x| grid[y][x]) {
            let max_side = (height - y).min(width - x);
            squares += (1..max_side)
                .filter(|&s| grid[y][x + s] && grid[y + s][x] && grid[y + s][x + s])
                .count();
        }
    }
    squares
}

/// Counts squares at any rotation with a tree on all four corners.
///
/// Going clockwise, the sides of a square are one vector turned by 90 degrees
/// each time, so exactly one of them has dx >= 1 and dy >= 0. Using only that
/// side, which starts at the topmost corner (the top-left one if the square is
/// grid-aligned), finds each square once:
///
///   (x, y) -> (x + dx, y + dy) -> (x + dx - dy, y + dy + dx) -> (x - dy, y + dx)
fn part2(grid: &Grid) -> usize {
    let height = grid.len();
    let width = grid.first().map_or(0, Vec::len);
    let mut squares = 0;

    for y in 0..height {
        for x in (0..width).filter(|&x| grid[y][x]) {
            // Bounds: x + dx < width, x - dy >= 0 and y + dx + dy < height.
            for dx in 1..(width - x).min(height - y) {
                let max_dy = x.min(height - 1 - y - dx);
                squares += (0..=max_dy)
                    .filter(|&dy| {
                        grid[y + dx][x - dy]
                            && grid[y + dy][x + dx]
                            && grid[y + dx + dy][x + dx - dy]
                    })
                    .count();
            }
        }
    }
    squares
}

fn main() -> Result<()> {
    let path = env::args().nth(1).unwrap_or_else(|| "input.txt".into());
    let input = fs::read_to_string(&path).map_err(|e| format!("cannot read {path}: {e}"))?;
    let grid = parse(&input)?;
    println!("Part 1: {}", part1(&grid));
    println!("Part 2: {}", part2(&grid));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn examples_part1() {
        for (map, expected) in [
            ("#...#\n.....\n.....\n.....\n#...#", 1),
            (".#..#\n.....\n.....\n.#..#\n.....", 1),
            (".....\n.....\n.##..\n.##..\n.....", 1),
            ("#.###\n.##.#\n##.##\n.#.#.\n.##.#", 1),
            ("#..#\n.##.\n.##.\n#..#", 2),
            ("#...#\n.....\n..#.#\n.....\n#.#.#", 2),
            ("#...#..\n.......\n..#...#\n.......\n#...#..\n.......\n..#...#", 2),
            (".##..\n.##.#\n.....\n#.##.\n..##.", 2),
            ("#.#.#\n.....\n#.#.#\n.....\n#.#.#", 5),
            ("#####\n#####\n#####\n#####\n#####", 30),
        ] {
            assert_eq!(part1(&parse(map).unwrap()), expected, "\n{map}");
        }
    }

    #[test]
    fn examples_part2() {
        for (map, expected) in [
            ("#...#\n.....\n.....\n.....\n#...#", 1),
            (".#...\n....#\n.....\n#....\n...#.", 1),
            ("..#..\n.....\n#...#\n.....\n..#..", 1),
            ("....#..\n.......\n#......\n.......\n......#\n.......\n..#....", 1),
            ("#..#..#\n.......\n.......\n#..#..#\n.......\n.......\n#..#..#", 6),
            ("..#....\n....#..\n.#....#\n...#...\n#....#.\n..#....\n....#..", 6),
            ("#.###\n.##.#\n##.##\n.#.#.\n.##.#", 5),
            ("#######\n#######\n#######\n#######\n#######\n#######\n#######", 196),
        ] {
            assert_eq!(part2(&parse(map).unwrap()), expected, "\n{map}");
        }
    }

    #[test]
    fn rejects_bad_maps() {
        assert!(parse("#.\n#").is_err());
        assert!(parse("#x").is_err());
    }
}
