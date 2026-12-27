use std::{env, error::Error, fs};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// Added to the password start in part 2.
const START_OFFSET: u64 = 100_000_000_000_000;

#[derive(Debug)]
struct Puzzle {
    seed: Vec<char>,
    /// Position of the first password letter, counting from 1.
    start: u64,
    length: u64,
}

fn parse(input: &str) -> Result<Puzzle> {
    let field = |label: &str| {
        input
            .lines()
            .find_map(|line| line.trim().strip_prefix(label)?.strip_prefix(':'))
            .map(str::trim)
            .ok_or_else(|| format!("missing line {label:?}"))
    };

    let puzzle = Puzzle {
        seed: field("Seed")?.chars().collect(),
        start: field("Password start")?.parse()?,
        length: field("Password length")?.parse()?,
    };
    // Step 2 needs three letters, and step 1 adds only one to the seed.
    if puzzle.seed.len() < 2 {
        return Err("the seed needs at least 2 letters".into());
    }
    if puzzle.start == 0 {
        return Err("positions start at 1".into());
    }
    let end = puzzle.start.checked_add(puzzle.length);
    if end.and_then(|end| end.checked_add(START_OFFSET)).is_none() {
        return Err("password position is too large".into());
    }
    Ok(puzzle)
}

/// Letter at a position (from 1) of the extended string, without building it.
///
/// Step N adds N letters, so N(N - 1)/2 letters were added before it. It copies
/// positions N to 2N - 1 in reverse, so the letter it adds at offset k (from 0)
/// comes from position 2N - 1 - k. That is roughly the square root of the
/// original position, so a handful of jumps always ends inside the seed.
fn letter_at(seed: &[char], mut position: u64) -> char {
    let seed_length = seed.len() as u64;
    while position > seed_length {
        let added = u128::from(position - seed_length - 1);
        // The largest N for which N(N - 1)/2 <= added.
        let step = ((8 * added + 1).isqrt() + 1) / 2;
        let offset = added - step * (step - 1) / 2;
        position = (2 * step - 1 - offset) as u64;
    }
    seed[position as usize - 1]
}

/// The password when its first letter is at position `start`.
fn password(puzzle: &Puzzle, start: u64) -> String {
    (start..start + puzzle.length)
        .map(|position| letter_at(&puzzle.seed, position))
        .collect()
}

fn part1(puzzle: &Puzzle) -> String {
    password(puzzle, puzzle.start)
}

fn part2(puzzle: &Puzzle) -> String {
    password(puzzle, puzzle.start + START_OFFSET)
}

fn main() -> Result<()> {
    let path = env::args().nth(1).unwrap_or_else(|| "input.txt".into());
    let input = fs::read_to_string(&path).map_err(|e| format!("cannot read {path}: {e}"))?;
    let puzzle = parse(&input)?;
    println!("Part 1: {}", part1(&puzzle));
    println!("Part 2: {}", part2(&puzzle));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str = "Seed: abcde\nPassword start: 60\nPassword length: 8\n";

    /// Builds the string literally, as the puzzle describes it.
    fn extend(seed: &str, steps: usize) -> String {
        let mut text: Vec<char> = seed.chars().collect();
        for n in 1..=steps {
            let copy: Vec<char> = text[n - 1..2 * n - 1].iter().rev().copied().collect();
            text.extend(copy);
        }
        text.into_iter().collect()
    }

    #[test]
    fn example_part1() {
        assert_eq!(part1(&parse(EXAMPLE).unwrap()), "dceacbed");
    }

    #[test]
    fn example_part2() {
        assert_eq!(part2(&parse(EXAMPLE).unwrap()), "edebcaac");
    }

    #[test]
    fn example_string() {
        let expected = "abcdeacbedccaedebcaecdebcaaccdebcdeaccdebbedeaccdeacbedeaccdceacbedeacc";
        assert_eq!(extend("abcde", 11), expected);
    }

    #[test]
    fn tracing_matches_simulation() {
        for seed in ["ab", "abc", "abcde", "abcdefghijklmnopqrstuvwxyz"] {
            let letters: Vec<char> = seed.chars().collect();
            for (i, expected) in extend(seed, 400).chars().enumerate() {
                assert_eq!(letter_at(&letters, i as u64 + 1), expected, "{seed} at {}", i + 1);
            }
        }
    }

    #[test]
    fn handles_huge_positions() {
        let seed = ['a', 'b', 'c'];
        assert!(seed.contains(&letter_at(&seed, u64::MAX)));
    }

    #[test]
    fn rejects_bad_input() {
        for input in [
            "Seed: abc\nPassword start: 1",
            "Seed: a\nPassword start: 1\nPassword length: 1",
            "Seed: abc\nPassword start: 0\nPassword length: 1",
        ] {
            assert!(parse(input).is_err(), "{input}");
        }
    }
}
