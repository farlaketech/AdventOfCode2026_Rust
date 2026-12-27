use std::{
    collections::{HashMap, HashSet, VecDeque},
    env,
    error::Error,
    fs,
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

type Id = u64;
/// Connected lights per light. Sets, so a wire listed twice counts once.
type Wires = HashMap<Id, HashSet<Id>>;
type Point = (i64, i64);

/// Where three lights must end up, and the light to locate (from the puzzle).
const ANCHORS: [(Id, Point); 3] = [(1, (47, 30)), (2, (29, 59)), (3, (56, 35))];
const TARGET: Id = 2026;

fn parse(input: &str) -> Result<Wires> {
    let id = |text: &str| {
        text.trim()
            .parse::<Id>()
            .map_err(|e| format!("invalid light ID {text:?}: {e}"))
    };

    let mut wires = Wires::new();
    for line in input.lines().map(str::trim).filter(|line| !line.is_empty()) {
        let (light, others) = line
            .split_once('-')
            .ok_or_else(|| format!("missing '-' in line {line:?}"))?;
        let light = id(light)?;
        for other in others.split(',') {
            let other = id(other)?;
            wires.entry(light).or_default().insert(other);
            wires.entry(other).or_default().insert(light);
        }
    }
    Ok(wires)
}

/// Number of steps from `start` to every light (breadth-first search).
fn distances(wires: &Wires, start: Id) -> HashMap<Id, usize> {
    let mut distance = HashMap::from([(start, 0)]);
    let mut queue = VecDeque::from([start]);
    while let Some(light) = queue.pop_front() {
        let next = distance[&light] + 1;
        for &other in &wires[&light] {
            distance.entry(other).or_insert_with(|| {
                queue.push_back(other);
                next
            });
        }
    }
    distance
}

/// Side length N of the N x N grid.
fn side_length(wires: &Wires) -> Result<usize> {
    let lights = wires.len();
    (1..=lights)
        .take_while(|n| n * n <= lights)
        .find(|n| n * n == lights)
        .ok_or_else(|| format!("{lights} lights do not form a square grid").into())
}

/// The four corners: the only lights with exactly two connections.
fn corners(wires: &Wires) -> Result<[Id; 4]> {
    let corners: Vec<Id> = wires
        .iter()
        .filter(|(_, others)| others.len() == 2)
        .map(|(&light, _)| light)
        .collect();
    corners
        .try_into()
        .map_err(|found: Vec<Id>| format!("expected 4 corners, found {}", found.len()).into())
}

/// ID of the light in the middle of the grid.
///
/// In an N x N grid, only the middle light is exactly N - 1 steps away from all
/// four corners.
fn part1(wires: &Wires) -> Result<Id> {
    let side = side_length(wires)?;
    if side % 2 == 0 {
        return Err(format!("a {side} x {side} grid has no middle light").into());
    }

    let from_corners = corners(wires)?.map(|corner| distances(wires, corner));
    wires
        .keys()
        .copied()
        .find(|light| from_corners.iter().all(|d| d.get(light) == Some(&(side - 1))))
        .ok_or_else(|| "no light is in the middle".into())
}

/// Position of every light, with an arbitrary corner at (0, 0).
///
/// With a the distance to that corner and b the distance to a corner next to
/// it, at (N - 1, 0):  a = x + y  and  b = (N - 1 - x) + y.
fn unfold(wires: &Wires) -> Result<HashMap<Id, Point>> {
    let last = side_length(wires)? as i64 - 1;
    let corners = corners(wires)?;
    let from_origin = distances(wires, corners[0]);
    let neighbour = corners
        .into_iter()
        .find(|corner| from_origin.get(corner).is_some_and(|&d| d as i64 == last))
        .ok_or("the lights do not form a square grid")?;

    let from_neighbour = distances(wires, neighbour);
    Ok(from_origin
        .iter()
        .map(|(&light, &a)| {
            let (a, b) = (a as i64, from_neighbour[&light] as i64);
            (light, ((a - b + last) / 2, (a + b - last) / 2))
        })
        .collect())
}

/// Position of `target` once the grid is flipped, rotated and moved so that
/// every anchor light is at its required position.
fn locate(wires: &Wires, anchors: &[(Id, Point); 3], target: Id) -> Result<Point> {
    // Each row (a, b, c, d) maps (x, y) to (ax + by, cx + dy).
    const ORIENTATIONS: [(i64, i64, i64, i64); 8] = [
        (1, 0, 0, 1),
        (0, -1, 1, 0),
        (-1, 0, 0, -1),
        (0, 1, -1, 0),
        (-1, 0, 0, 1),
        (1, 0, 0, -1),
        (0, 1, 1, 0),
        (0, -1, -1, 0),
    ];

    let grid = unfold(wires)?;
    let position = |light: Id| {
        grid.get(&light)
            .copied()
            .ok_or_else(|| format!("light {light} is not in the grid"))
    };
    let target = position(target)?;
    let origin = position(anchors[0].0)?;
    let mut lights = [(0, 0); 3];
    for (light, (id, _)) in lights.iter_mut().zip(anchors) {
        *light = position(*id)?;
    }

    let mut found = HashSet::new();
    for (a, b, c, d) in ORIENTATIONS {
        // Turn around the first anchor, which is then always in place.
        let place = |(x, y): Point| {
            let (x, y) = (x - origin.0, y - origin.1);
            let (to_x, to_y) = anchors[0].1;
            (to_x + a * x + b * y, to_y + c * x + d * y)
        };
        if lights.iter().zip(anchors).all(|(&light, &(_, wanted))| place(light) == wanted) {
            found.insert(place(target));
        }
    }

    match found.len() {
        1 => Ok(found.into_iter().next().unwrap()),
        0 => Err("no orientation puts the three lights in place".into()),
        _ => Err("the three lights do not fix a single orientation".into()),
    }
}

/// Coordinates of light 2026 in the correctly oriented grid.
fn part2(wires: &Wires) -> Result<Point> {
    locate(wires, &ANCHORS, TARGET)
}

fn main() -> Result<()> {
    let path = env::args().nth(1).unwrap_or_else(|| "input.txt".into());
    let input = fs::read_to_string(&path).map_err(|e| format!("cannot read {path}: {e}"))?;
    let wires = parse(&input)?;
    println!("Part 1: {}", part1(&wires)?);
    let (x, y) = part2(&wires)?;
    println!("Part 2: {x},{y}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str = "7-8\n6-9,8\n1-4,6\n5-7,6,2\n9-2,4\n3-1\n8-3\n";

    #[test]
    fn example_part1() {
        assert_eq!(part1(&parse(EXAMPLE).unwrap()).unwrap(), 6);
    }

    #[test]
    fn example_part2() {
        let wires = parse(EXAMPLE).unwrap();
        let anchors = [(1, (11, 20)), (2, (10, 22)), (3, (12, 20))];
        assert_eq!(locate(&wires, &anchors, 7).unwrap(), (12, 22));
    }

    #[test]
    fn rejects_impossible_anchors() {
        let wires = parse(EXAMPLE).unwrap();
        let anchors = [(1, (11, 20)), (2, (10, 22)), (3, (50, 50))];
        assert!(locate(&wires, &anchors, 7).is_err());
    }

    #[test]
    fn rejects_bad_input() {
        assert!(parse("1,2").is_err());
        assert!(parse("1-x").is_err());
        // 2 x 2 grid: no middle light.
        assert!(part1(&parse("1-2,3\n4-2,3").unwrap()).is_err());
        // Not a square number of lights.
        assert!(part1(&parse("1-2\n2-3").unwrap()).is_err());
    }
}
