use std::{cmp::Reverse, collections::HashMap, env, error::Error, fs};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// Returns the distinct IDs, most frequent first.
/// Ties are broken by ID so the result is deterministic.
fn rank_ids(input: &str) -> Result<Vec<u64>> {
    let mut counts: HashMap<u64, usize> = HashMap::new();
    for token in input.split_whitespace() {
        let id = token
            .parse()
            .map_err(|e| format!("invalid ID {token:?}: {e}"))?;
        *counts.entry(id).or_default() += 1;
    }

    if counts.len() < 3 {
        return Err(format!("need at least 3 distinct IDs, found {}", counts.len()).into());
    }

    let mut ranked: Vec<(u64, usize)> = counts.into_iter().collect();
    ranked.sort_unstable_by_key(|&(id, count)| (Reverse(count), id));
    Ok(ranked.into_iter().map(|(id, _)| id).collect())
}

fn product(ids: &[u64]) -> Result<u64> {
    ids.iter()
        .try_fold(1u64, |acc, &id| acc.checked_mul(id))
        .ok_or_else(|| "product does not fit in a u64".into())
}

/// Product of the three most common IDs.
fn part1(ranked: &[u64]) -> Result<u64> {
    product(&ranked[..3])
}

/// Product of the three least common IDs.
fn part2(ranked: &[u64]) -> Result<u64> {
    product(&ranked[ranked.len() - 3..])
}

fn main() -> Result<()> {
    let path = env::args().nth(1).unwrap_or_else(|| "input.txt".into());
    let input = fs::read_to_string(&path).map_err(|e| format!("cannot read {path}: {e}"))?;
    let ranked = rank_ids(&input)?;
    println!("Part 1: {}", part1(&ranked)?);
    println!("Part 2: {}", part2(&ranked)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str = "57 57 55 57 76 78 57 45 43 78 43 76 43 78 57 45 57 76 43 43 76";

    #[test]
    fn example_part1() {
        assert_eq!(part1(&rank_ids(EXAMPLE).unwrap()).unwrap(), 186_276);
    }

    #[test]
    fn example_part2() {
        assert_eq!(part2(&rank_ids(EXAMPLE).unwrap()).unwrap(), 193_050);
    }

    #[test]
    fn rejects_bad_input() {
        assert!(rank_ids("1 2 2").is_err());
        assert!(rank_ids("1 2 x").is_err());
    }
}
