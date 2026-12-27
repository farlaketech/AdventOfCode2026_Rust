use std::{collections::HashSet, env, error::Error, fs};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// Displayed values. Checked arithmetic reports an error if one ever overflows.
type Value = u128;

#[derive(Debug)]
enum Button {
    /// Digits are kept as text, because these operations work on the display.
    Append(String),
    Multiply(Value),
    Divide(Value),
    Replace(String, String),
    Octal,
    Backspace,
}

fn digits(text: &str) -> Result<String> {
    if !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit()) {
        Ok(text.to_string())
    } else {
        Err(format!("expected a number, found {text:?}").into())
    }
}

impl Button {
    /// Parses the text between the square brackets.
    fn parse(label: &str) -> Result<Self> {
        Ok(match label {
            "oct" => Self::Octal,
            "bksp" => Self::Backspace,
            _ => {
                if let Some(factor) = label.strip_prefix('*') {
                    Self::Multiply(digits(factor)?.parse()?)
                } else if let Some(divisor) = label.strip_prefix('/') {
                    match digits(divisor)?.parse()? {
                        0 => return Err("button divides by zero".into()),
                        divisor => Self::Divide(divisor),
                    }
                } else if let Some((from, to)) = label.split_once("->") {
                    Self::Replace(digits(from)?, digits(to)?)
                } else {
                    Self::Append(digits(label)?)
                }
            }
        })
    }

    fn press(&self, value: Value) -> Result<Value> {
        let too_large = || format!("value too large after pressing {self:?} on {value}");
        // Parsing drops leading zeros, so appending to "0" replaces it.
        let read = |display: String| display.parse::<Value>().map_err(|_| too_large());

        Ok(match self {
            Self::Append(suffix) => read(format!("{value}{suffix}"))?,
            Self::Multiply(factor) => value.checked_mul(*factor).ok_or_else(too_large)?,
            Self::Divide(divisor) => value / divisor,
            Self::Replace(from, to) => read(value.to_string().replace(from.as_str(), to))?,
            Self::Octal => read(format!("{value:o}"))?,
            Self::Backspace => value / 10,
        })
    }
}

fn parse(input: &str) -> Result<Vec<Button>> {
    input
        .split_whitespace()
        .map(|token| {
            let label = token
                .strip_prefix('[')
                .and_then(|rest| rest.strip_suffix(']'))
                .ok_or_else(|| format!("invalid button {token:?}"))?;
            Button::parse(label)
        })
        .collect()
}

/// All distinct values reachable from 0 with at most `max_presses` presses.
/// A press that would give more than `max_value` does nothing.
fn reachable(buttons: &[Button], max_presses: usize, max_value: Value) -> Result<HashSet<Value>> {
    let mut seen = HashSet::from([0]);
    let mut frontier = vec![0];

    for _ in 0..max_presses {
        if frontier.is_empty() {
            break;
        }
        let mut next = Vec::new();
        for &value in &frontier {
            for button in buttons {
                let result = button.press(value)?;
                // Values seen before were reached in as few presses already.
                if result <= max_value && seen.insert(result) {
                    next.push(result);
                }
            }
        }
        frontier = next;
    }
    Ok(seen)
}

fn sum(values: HashSet<Value>) -> Result<Value> {
    values
        .into_iter()
        .try_fold(0, Value::checked_add)
        .ok_or_else(|| "sum is too large".into())
}

/// Sum of every distinct value reachable in at most three presses.
fn part1(buttons: &[Button]) -> Result<Value> {
    sum(reachable(buttons, 3, Value::MAX)?)
}

/// Sum of every distinct value reachable on a four-digit screen.
fn part2(buttons: &[Button]) -> Result<Value> {
    sum(reachable(buttons, usize::MAX, 9999)?)
}

fn main() -> Result<()> {
    let path = env::args().nth(1).unwrap_or_else(|| "input.txt".into());
    let input = fs::read_to_string(&path).map_err(|e| format!("cannot read {path}: {e}"))?;
    let buttons = parse(&input)?;
    println!("Part 1: {}", part1(&buttons)?);
    println!("Part 2: {}", part2(&buttons)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str = "[9] [*9] [/2] [1->9] [oct] [bksp]";

    #[test]
    fn button_examples() {
        for (label, before, after) in [
            ("3", 0, 3),
            ("3", 3, 33),
            ("*11", 0, 0),
            ("*11", 123, 1353),
            ("/7", 118, 16),
            ("/7", 16, 2),
            ("1->8", 101, 808),
            ("0->8", 0, 8),
            ("oct", 123, 173),
            ("oct", 173, 255),
            ("bksp", 26, 2),
            ("bksp", 2, 0),
            ("bksp", 0, 0),
        ] {
            let button = Button::parse(label).unwrap();
            assert_eq!(button.press(before).unwrap(), after, "[{label}] on {before}");
        }
    }

    #[test]
    fn example_reachable() {
        let mut values: Vec<Value> = reachable(&parse(EXAMPLE).unwrap(), 3, Value::MAX)
            .unwrap()
            .into_iter()
            .collect();
        values.sort_unstable();
        assert_eq!(
            values,
            [
                0, 1, 2, 4, 5, 8, 9, 11, 13, 36, 40, 49, 81, 89, 99, 119, 121, 143, 729, 819, 891,
                999
            ]
        );
    }

    #[test]
    fn example_part1() {
        assert_eq!(part1(&parse(EXAMPLE).unwrap()).unwrap(), 4268);
    }

    #[test]
    fn example_part2() {
        assert_eq!(part2(&parse(EXAMPLE).unwrap()).unwrap(), 35_332_647);
    }

    #[test]
    fn too_large_result_does_nothing() {
        // 1, 2, 4, ..., 4096, 8192, and then [*2] has no effect.
        let buttons = parse("[0->1] [*2]").unwrap();
        let values = reachable(&buttons, usize::MAX, 9999).unwrap();
        assert!(values.contains(&8192) && !values.contains(&16384));
    }

    #[test]
    fn rejects_bad_buttons() {
        for input in ["9", "[]", "[/0]", "[+3]", "[1->]"] {
            assert!(parse(input).is_err(), "{input}");
        }
    }
}
