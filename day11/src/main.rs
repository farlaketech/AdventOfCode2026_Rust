use std::{collections::BTreeMap, env, error::Error, fs};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

const ITEM: i64 = 2026;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Operation {
    /// `acc = acc + X`
    Add(i64),
    /// `acc = X - acc`
    SubtractFrom(i64),
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Condition {
    Always,
    Less(i64),
    Greater(i64),
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Instruction {
    operation: Operation,
    condition: Condition,
}

fn parse(input: &str) -> Result<Vec<Instruction>> {
    input
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| {
            parse_instruction(line).map_err(|e| format!("invalid instruction {line:?}: {e}").into())
        })
        .collect()
}

fn parse_instruction(line: &str) -> Result<Instruction> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let ["acc", "=", left, operator, right, condition @ ..] = &words[..] else {
        return Err("expected an assignment to acc".into());
    };
    Ok(Instruction {
        operation: match (*left, *operator, *right) {
            ("acc", "+", x) => Operation::Add(x.parse()?),
            (x, "-", "acc") => Operation::SubtractFrom(x.parse()?),
            _ => return Err("unknown operation".into()),
        },
        condition: match condition {
            [] => Condition::Always,
            ["if", "acc", "<", y] => Condition::Less(y.parse()?),
            ["if", "acc", ">", y] => Condition::Greater(y.parse()?),
            _ => return Err("unknown condition".into()),
        },
    })
}

impl Instruction {
    /// The accumulator after this instruction, or `None` if it overflows.
    fn run(&self, acc: i64) -> Option<i64> {
        let applies = match self.condition {
            Condition::Always => true,
            Condition::Less(y) => acc < y,
            Condition::Greater(y) => acc > y,
        };
        match self.operation {
            _ if !applies => Some(acc),
            Operation::Add(x) => acc.checked_add(x),
            Operation::SubtractFrom(x) => x.checked_sub(acc),
        }
    }

    /// First value that the condition treats differently from the one below it.
    fn boundary(&self) -> Option<i64> {
        match self.condition {
            Condition::Always => None,
            Condition::Less(y) => Some(y),
            Condition::Greater(y) => y.checked_add(1),
        }
    }
}

/// Runs the whole program on an item number and returns its location ID.
fn locate(program: &[Instruction], item: i64) -> Result<i64> {
    program
        .iter()
        .try_fold(item, |acc, instruction| instruction.run(acc))
        .ok_or_else(|| "the accumulator does not fit in an i64".into())
}

fn part1(program: &[Instruction]) -> Result<i64> {
    locate(program, ITEM)
}

/// A range of accumulator values (both ends included), each of which is reached
/// from `count` different starting values.
#[derive(Clone, Copy)]
struct Range {
    low: i64,
    high: i64,
    count: i128,
}

/// Counts the starting values for which the program ends with `target`.
///
/// Follows all starting values through the program at once, as ranges of
/// accumulator values. An instruction splits at most one range in two, moves or
/// mirrors some of them, and adds up the counts where ranges overlap. So the
/// number of ranges stays small, even if the number of starting values is huge.
fn count_starts(program: &[Instruction], target: i64) -> Result<i128> {
    let overflow = || "the numbers in this program are too large";

    // An instruction with X changes the size of the accumulator by at most |X|,
    // so starting values further away than this can never end at the target.
    let limit = program
        .iter()
        .try_fold(target.checked_abs().ok_or_else(overflow)?, |sum, instruction| {
            let (Operation::Add(x) | Operation::SubtractFrom(x)) = instruction.operation;
            sum.checked_add(x.checked_abs()?)
        })
        .filter(|&limit| limit < i64::MAX / 4)
        .ok_or_else(overflow)?;

    let mut ranges = vec![Range { low: -limit, high: limit, count: 1 }];
    for instruction in program {
        // How much the count changes at a value, compared with the value below.
        let mut changes: BTreeMap<i64, i128> = BTreeMap::new();
        for Range { low, high, count } in ranges {
            let split = instruction.boundary().filter(|&b| low < b && b <= high);
            let parts = match split {
                Some(b) => [Some((low, b - 1)), Some((b, high))],
                None => [Some((low, high)), None],
            };
            // The condition is the same for a whole part, so its ends are enough.
            for (low, high) in parts.into_iter().flatten() {
                let a = instruction.run(low).ok_or_else(overflow)?;
                let b = instruction.run(high).ok_or_else(overflow)?;
                *changes.entry(a.min(b)).or_default() += count;
                *changes.entry(a.max(b) + 1).or_default() -= count;
            }
        }
        changes.retain(|_, change| *change != 0);

        let mut count = 0i128;
        ranges = Vec::new();
        let mut values = changes.into_iter().peekable();
        while let Some((low, change)) = values.next() {
            count = count.checked_add(change).ok_or_else(overflow)?;
            if let Some(&(next, _)) = values.peek() {
                if count != 0 {
                    ranges.push(Range { low, high: next - 1, count });
                }
            }
        }
    }

    Ok(ranges
        .iter()
        .find(|range| (range.low..=range.high).contains(&target))
        .map_or(0, |range| range.count))
}

/// Number of location IDs for which the program returns the item number.
fn part2(program: &[Instruction]) -> Result<i128> {
    count_starts(program, ITEM)
}

fn main() -> Result<()> {
    let path = env::args().nth(1).unwrap_or_else(|| "input.txt".into());
    let input = fs::read_to_string(&path).map_err(|e| format!("cannot read {path}: {e}"))?;
    let program = parse(&input)?;
    println!("Part 1: {}", part1(&program)?);
    println!("Part 2: {}", part2(&program)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str = "\
acc = acc + 48 if acc < 460
acc = 1538 - acc
acc = 2109 - acc if acc > 1055
acc = acc + 513
acc = acc + -8 if acc > 1554
acc = 3937 - acc
acc = 4773 - acc if acc > 2385
acc = acc + 1 if acc > 2380
acc = 4765 - acc if acc < 2382
acc = acc + -1 if acc < 2384
acc = 4769 - acc if acc < 2385
acc = acc + -359
";

    #[test]
    fn single_instructions() {
        for (line, before, after) in [
            ("acc = acc + -3", 11, 8),
            ("acc = 93 - acc", 8, 85),
            ("acc = acc + 10 if acc < 100", 90, 100),
            ("acc = acc + 10 if acc < 100", 100, 100),
            ("acc = acc + 10 if acc > 100", 100, 100),
            ("acc = acc + 10 if acc > 100", 101, 111),
        ] {
            let program = parse(line).unwrap();
            assert_eq!(locate(&program, before).unwrap(), after, "{line} on {before}");
        }
    }

    #[test]
    fn example_part1() {
        assert_eq!(part1(&parse(EXAMPLE).unwrap()).unwrap(), 3545);
    }

    #[test]
    fn example_part2() {
        assert_eq!(part2(&parse(EXAMPLE).unwrap()).unwrap(), 40);
    }

    #[test]
    fn example_location_ids() {
        let program = parse(EXAMPLE).unwrap();
        let ids: Vec<i64> =
            (-50_000..50_000).filter(|&id| locate(&program, id).unwrap() == ITEM).collect();
        assert_eq!(
            ids,
            [
                412, 415, 416, 421, 422, 423, 424, 429, 430, 433, 438, 441, 442, 447, 448, 449,
                450, 455, 456, 459, 460, 463, 464, 469, 470, 471, 472, 477, 478, 481, 486, 489,
                490, 495, 496, 497, 498, 503, 504, 507
            ]
        );
    }

    #[test]
    fn counts_match_trying_every_start() {
        for (program, target) in [
            ("acc = 0 - acc if acc < 0", 5),
            ("acc = 0 - acc if acc < 0", 0),
            ("acc = 0 - acc if acc < 0", -5),
            ("acc = acc + 3 if acc > 10\nacc = 30 - acc if acc < 15", 17),
        ] {
            let instructions = parse(program).unwrap();
            let expected = (-1000..1000)
                .filter(|&start| locate(&instructions, start).unwrap() == target)
                .count();
            let count = count_starts(&instructions, target).unwrap();
            assert_eq!(count, expected as i128, "{program} -> {target}");
        }
    }

    #[test]
    fn rejects_bad_instructions() {
        for line in ["acc = acc * 2", "acc = acc + x", "acc = acc + 1 if acc = 2", "nop"] {
            assert!(parse(line).is_err(), "{line}");
        }
    }
}
