use std::{env, error::Error, fs};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

const UNKNOWN: u8 = b'?';

/// Returns one barcode per non-empty line, as ASCII bytes.
fn parse(input: &str) -> Result<Vec<&[u8]>> {
    input
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| match line.chars().find(|&c| !"roygbv?".contains(c)) {
            Some(c) => Err(format!("unknown colour {c:?} in barcode {line:?}").into()),
            None => Ok(line.as_bytes()),
        })
        .collect()
}

/// Can `period` repeated instructions print this barcode?
///
/// Each instruction prints every `period`-th position, so all known colours in
/// such a group must be equal. Comparing only direct neighbours in a group is
/// not enough: in "r?b" with period 1, the '?' would hide the conflict.
fn is_printable(barcode: &[u8], period: usize) -> bool {
    (0..period).all(|start| {
        let mut known = barcode[start..]
            .iter()
            .step_by(period)
            .filter(|&&color| color != UNKNOWN);
        match known.next() {
            Some(first) => known.all(|color| color == first),
            None => true,
        }
    })
}

/// Fewest instructions that print the barcode. Its full length always works.
fn min_instructions(barcode: &[u8]) -> usize {
    (1..barcode.len())
        .find(|&period| is_printable(barcode, period))
        .unwrap_or(barcode.len())
}

/// Total number of instructions needed to reprint every barcode.
fn part1(barcodes: &[&[u8]]) -> usize {
    barcodes.iter().map(|barcode| min_instructions(barcode)).sum()
}

/// Fewest instructions when all lines together form one long barcode.
fn part2(barcodes: &[&[u8]]) -> usize {
    min_instructions(&barcodes.concat())
}

fn main() -> Result<()> {
    let path = env::args().nth(1).unwrap_or_else(|| "input.txt".into());
    let input = fs::read_to_string(&path).map_err(|e| format!("cannot read {path}: {e}"))?;
    let barcodes = parse(&input)?;
    println!("Part 1: {}", part1(&barcodes));
    println!("Part 2: {}", part2(&barcodes));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str = "rgbrgbrgbr\n?rv\no??v???y\n??bg?v??\n??b?????\n???\n";

    #[test]
    fn example_barcodes() {
        let costs: Vec<usize> = parse(EXAMPLE)
            .unwrap()
            .into_iter()
            .map(min_instructions)
            .collect();
        assert_eq!(costs, [3, 2, 5, 4, 1, 1]);
    }

    #[test]
    fn example_part1() {
        assert_eq!(part1(&parse(EXAMPLE).unwrap()), 16);
    }

    #[test]
    fn example_part2() {
        let document = "rro??\n?g\n?g???\n??r?????\n??g?\n??\nyy?v?o\n???v\n\
                        b?g??\n?y??v?or\n????r?o\n??\n?????\n?r??v?r\n";
        assert_eq!(part2(&parse(document).unwrap()), 16);
    }

    #[test]
    fn unknown_does_not_hide_conflict() {
        assert_eq!(min_instructions(b"r?b"), 3);
    }

    #[test]
    fn rejects_unknown_colour() {
        assert!(parse("rgx").is_err());
    }
}
