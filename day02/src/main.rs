use std::{env, error::Error, fs};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// The repeating waypoint pattern. The robot starts at index 0 (red).
const COLORS: &str = "roygbv";

/// Converts the program into indices within the colour pattern.
fn parse(input: &str) -> Result<Vec<usize>> {
    input
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| {
            COLORS
                .find(c)
                .ok_or_else(|| format!("unknown colour {c:?}").into())
        })
        .collect()
}

/// Distance to the next waypoint of colour `to`, always 1 to 6:
/// going to the current colour means a full lap, not standing still.
fn distance(from: usize, to: usize) -> usize {
    let n = COLORS.len();
    (to + n - from - 1) % n + 1
}

/// Total distance travelled when following the program from red.
fn part1(program: &[usize]) -> usize {
    let mut position = 0;
    let mut total = 0;
    for &target in program {
        total += distance(position, target);
        position = target;
    }
    total
}

/// Total distance when every instruction is the one that moves the robot furthest.
///
/// The current colour is always best (6), then the colour just before it in the
/// pattern (5), and so on. Starting from red, the robot therefore uses up all of
/// r, then v, b, g, y and o, so sorting in that order gives the greedy program.
fn part2(program: &[usize]) -> usize {
    let n = COLORS.len();
    let mut rearranged = program.to_vec();
    rearranged.sort_unstable_by_key(|&color| (n - color) % n);
    part1(&rearranged)
}

fn main() -> Result<()> {
    let path = env::args().nth(1).unwrap_or_else(|| "input.txt".into());
    let input = fs::read_to_string(&path).map_err(|e| format!("cannot read {path}: {e}"))?;
    let program = parse(&input)?;
    println!("Part 1: {}", part1(&program));
    println!("Part 2: {}", part2(&program));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn examples_part1() {
        for (program, expected) in [("obbvb", 16), ("roygbv", 11), ("vbgyor", 30), ("vvvvvv", 35)] {
            assert_eq!(part1(&parse(program).unwrap()), expected, "{program}");
        }
    }

    #[test]
    fn examples_part2() {
        for (program, expected) in [
            ("rybryb", 32),
            ("vrvbvg", 33),
            ("groovyyoyo", 55),
            ("roygbvroygbvroygbv", 103),
        ] {
            assert_eq!(part2(&parse(program).unwrap()), expected, "{program}");
        }
    }

    #[test]
    fn rejects_unknown_colour() {
        assert!(parse("rox").is_err());
    }
}
