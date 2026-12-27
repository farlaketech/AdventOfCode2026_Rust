use std::{
    collections::{BTreeMap, HashMap},
    env,
    error::Error,
    fs,
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

type Point = (i64, i64);

#[derive(Debug, Clone, Copy)]
enum Rule<'a> {
    At(Point),
    From(Point, &'a str),
    Between(&'a str, &'a str),
}

/// Descriptions in input order. A location can be described more than once.
type Rules<'a> = Vec<(&'a str, Rule<'a>)>;

/// Parses "123,456" as well as signed offsets such as "-2,+8".
fn parse_point(text: &str) -> Result<Point> {
    let (x, y) = text
        .split_once(',')
        .ok_or_else(|| format!("invalid coordinates {text:?}"))?;
    Ok((x.parse()?, y.parse()?))
}

fn parse(input: &str) -> Result<Rules<'_>> {
    let mut rules = Rules::new();
    for line in input.lines().map(str::trim).filter(|line| !line.is_empty()) {
        let words: Vec<&str> = line.split_whitespace().collect();
        let (name, rule) = match words[..] {
            [name, "is", "at", point] => (name, Rule::At(parse_point(point)?)),
            [name, "is", "between", a, "and", b] => (name, Rule::Between(a, b)),
            [name, "is", offset, "from", base] => (name, Rule::From(parse_point(offset)?, base)),
            _ => return Err(format!("invalid instruction {line:?}").into()),
        };
        rules.push((name, rule));
    }
    Ok(rules)
}

impl Rule<'_> {
    /// The described point, or `None` if a location it needs is not known yet.
    fn evaluate(&self, known: &HashMap<&str, Point>) -> Result<Option<Point>> {
        let point = match *self {
            Rule::At(point) => Some(point),
            Rule::From((dx, dy), base) => known.get(base).map(|(x, y)| (x + dx, y + dy)),
            Rule::Between(a, b) => match (known.get(a), known.get(b)) {
                (Some((ax, ay)), Some((bx, by))) => {
                    let (x, y) = (ax + bx, ay + by);
                    if x % 2 != 0 || y % 2 != 0 {
                        return Err(format!("no whole point between {a} and {b}").into());
                    }
                    Some((x / 2, y / 2))
                }
                _ => None,
            },
        };
        Ok(point)
    }
}

/// Finds every location that can be found.
///
/// Repeats all descriptions until a full pass finds nothing new. One usable
/// description per location is enough; others may lead nowhere or in a circle.
/// Descriptions of the same location that contradict each other are an error.
fn locate_all<'a>(rules: &Rules<'a>) -> Result<HashMap<&'a str, Point>> {
    let mut known = HashMap::new();
    loop {
        let before = known.len();
        for (name, rule) in rules {
            if let Some(point) = rule.evaluate(&known)? {
                if *known.entry(*name).or_insert(point) != point {
                    return Err(format!("descriptions of {name} contradict each other").into());
                }
            }
        }
        if known.len() == before {
            return Ok(known);
        }
    }
}

/// Coordinates of the shovel.
fn part1(rules: &Rules) -> Result<Point> {
    locate_all(rules)?
        .get("SHOVEL")
        .copied()
        .ok_or_else(|| "the shovel cannot be found".into())
}

/// Arithmetic modulo a large prime, so that dividing is always exact and
/// numbers never grow. Coordinates are far smaller than the prime, so the real
/// value can be read back at the end.
mod modular {
    const PRIME: i128 = (1 << 61) - 1;
    /// Fractions end up as huge values; real coordinates stay well below this.
    const LIMIT: i128 = 1 << 40;

    pub fn reduce(value: i128) -> i128 {
        value.rem_euclid(PRIME)
    }

    /// 1 / value, using Fermat's little theorem: value^(PRIME - 2).
    pub fn inverse(value: i128) -> i128 {
        let (mut result, mut base, mut exponent) = (1, reduce(value), PRIME - 2);
        while exponent > 0 {
            if exponent & 1 == 1 {
                result = reduce(result * base);
            }
            base = reduce(base * base);
            exponent >>= 1;
        }
        result
    }

    /// Reads back a whole number, or `None` if the value was a fraction.
    pub fn to_integer(value: i128) -> Option<i64> {
        let signed = if value > PRIME / 2 { value - PRIME } else { value };
        (signed.abs() < LIMIT).then_some(signed as i64)
    }
}

/// The sum of factor * location over all `terms` equals `sum`, for x and for y.
struct Equation<'a> {
    terms: BTreeMap<&'a str, i128>,
    sum: [i128; 2],
}

impl<'a> Equation<'a> {
    fn new(name: &'a str, rule: &Rule<'a>) -> Self {
        let point = |(x, y): Point| [x, y].map(|v| modular::reduce(v.into()));
        let (terms, sum) = match *rule {
            Rule::At(at) => (vec![(name, 1)], point(at)),
            Rule::From(offset, base) => (vec![(name, 1), (base, -1)], point(offset)),
            Rule::Between(a, b) => (vec![(name, 2), (a, -1), (b, -1)], [0, 0]),
        };
        let mut equation = Self { terms: BTreeMap::new(), sum };
        for (location, factor) in terms {
            equation.add_term(location, factor);
        }
        equation
    }

    fn add_term(&mut self, location: &'a str, factor: i128) {
        let total = self.terms.entry(location).or_insert(0);
        *total = modular::reduce(*total + factor);
        if *total == 0 {
            self.terms.remove(location);
        }
    }

    /// Adds `factor` times another equation.
    fn add(&mut self, other: &Self, factor: i128) {
        for (&location, &other_factor) in &other.terms {
            self.add_term(location, modular::reduce(factor * other_factor));
        }
        for (sum, other_sum) in self.sum.iter_mut().zip(other.sum) {
            *sum = modular::reduce(*sum + factor * other_sum);
        }
    }

    fn scale(&mut self, factor: i128) {
        for value in self.terms.values_mut().chain(&mut self.sum) {
            *value = modular::reduce(*value * factor);
        }
    }
}

/// Finds one location by treating all descriptions as simultaneous equations
/// (Gaussian elimination).
///
/// Every equation is used to eliminate one location from all later ones. The
/// target is only chosen when nothing else is left, and that equation then
/// gives its coordinates.
fn solve_for(rules: &Rules, target: &str) -> Result<Point> {
    let mut solved: Vec<(&str, Equation)> = Vec::new();
    for (name, rule) in rules {
        let mut equation = Equation::new(name, rule);
        for (location, other) in &solved {
            if let Some(&factor) = equation.terms.get(location) {
                equation.add(other, -factor);
            }
        }

        let chosen = equation
            .terms
            .iter()
            .find(|(location, _)| **location != target)
            .or_else(|| equation.terms.iter().next())
            .map(|(&location, &factor)| (location, factor));
        match chosen {
            Some((location, factor)) => {
                equation.scale(modular::inverse(factor));
                solved.push((location, equation));
            }
            None if equation.sum != [0, 0] => {
                return Err(format!("a description of {name} contradicts the others").into());
            }
            None => {}
        }
    }

    let (_, equation) = solved
        .iter()
        .find(|(location, _)| *location == target)
        .ok_or_else(|| format!("location {target} cannot be found"))?;
    match equation.sum.map(modular::to_integer) {
        [Some(x), Some(y)] => Ok((x, y)),
        _ => Err(format!("location {target} is not at whole coordinates").into()),
    }
}

/// Coordinates of the X, which only follow from the descriptions together.
fn part2(rules: &Rules) -> Result<Point> {
    solve_for(rules, "X")
}

fn main() -> Result<()> {
    let path = env::args().nth(1).unwrap_or_else(|| "input.txt".into());
    let input = fs::read_to_string(&path).map_err(|e| format!("cannot read {path}: {e}"))?;
    let rules = parse(&input)?;
    let (x, y) = part1(&rules)?;
    println!("Part 1: {x},{y}");
    let (x, y) = part2(&rules)?;
    println!("Part 2: {x},{y}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str = "\
A is at 10606,13707
B is +17,-161 from A
C is -91,+60 from D
E is at 10379,13888
G is +0,-0 from H
SHOVEL is between F and C
F is at 9960,13817
D is between E and B
";

    #[test]
    fn example_part1() {
        assert_eq!(part1(&parse(EXAMPLE).unwrap()).unwrap(), (10185, 13797));
    }

    #[test]
    fn example_steps() {
        let known = locate_all(&parse(EXAMPLE).unwrap()).unwrap();
        for (name, expected) in [
            ("B", (10623, 13546)),
            ("D", (10501, 13717)),
            ("C", (10410, 13777)),
        ] {
            assert_eq!(known[name], expected, "{name}");
        }
        assert!(!known.contains_key("G"));
    }

    #[test]
    fn equations_agree_with_example() {
        let rules = parse(EXAMPLE).unwrap();
        for (name, point) in locate_all(&rules).unwrap() {
            assert_eq!(solve_for(&rules, name).unwrap(), point, "{name}");
        }
        assert!(solve_for(&rules, "G").is_err());
    }

    #[test]
    fn part2_uses_descriptions_backwards() {
        let rules = parse("A is at 121,-464\nA is -2,+8 from X").unwrap();
        assert_eq!(part2(&rules).unwrap(), (123, -472));
    }

    #[test]
    fn part2_combines_descriptions() {
        // Neither B nor X follows from a single description.
        let rules = parse("A is at 0,0\nX is +2,-3 from B\nB is between A and X").unwrap();
        assert_eq!(part2(&rules).unwrap(), (4, -6));
    }

    #[test]
    fn part2_reports_errors() {
        for input in [
            "X is +1,+1 from B",
            "X is at 1,1\nX is at 2,2",
            "A is at 0,0\nB is at 1,1\nX is between A and B",
        ] {
            assert!(part2(&parse(input).unwrap()).is_err(), "{input}");
        }
    }

    #[test]
    fn uses_any_solvable_description() {
        // The first description leads nowhere, the second goes in a circle.
        let input = "SHOVEL is +1,+1 from H\nSHOVEL is +1,+1 from A\nA is -1,-1 from SHOVEL\n\
                     SHOVEL is between B and C\nB is at 0,0\nC is at 4,6";
        assert_eq!(part1(&parse(input).unwrap()).unwrap(), (2, 3));
    }

    #[test]
    fn reports_contradictions() {
        let input = "SHOVEL is at 1,1\nSHOVEL is at 2,2";
        assert!(part1(&parse(input).unwrap()).is_err());
    }

    #[test]
    fn reports_unsolvable_locations() {
        for input in [
            "SHOVEL is +0,-0 from H",
            "SHOVEL is +1,+1 from A\nA is between SHOVEL and SHOVEL",
            "SHOVEL is between A and B\nA is at 0,0\nB is at 1,2",
        ] {
            assert!(part1(&parse(input).unwrap()).is_err(), "{input}");
        }
        assert!(parse("SHOVEL is under A").is_err());
    }
}
