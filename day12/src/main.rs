use std::{
    cmp::Reverse,
    collections::{BTreeMap, BinaryHeap, HashMap, VecDeque},
    env,
    error::Error,
    fs,
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// Positions and distances in tiles. A route can in theory visit every tile of the
/// map, and that number does not always fit in 64 bits.
type Tiles = u128;

const START_ROOM: char = 'T';
const EXPANSIONS: u32 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Side {
    Top,
    Bottom,
    Left,
    Right,
}

/// An open tile in the outer wall of an area. The offset counts tiles from the
/// left (top and bottom walls) or from the top (left and right walls).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct Door {
    side: Side,
    offset: Tiles,
}

/// Fewest steps between two doors of an area without leaving it.
#[derive(Debug, Clone, Copy)]
struct Passage {
    from: Door,
    to: Door,
    steps: Tiles,
}

struct Room {
    /// Recursive mode: names of the rooms to deploy.
    template: Vec<Vec<char>>,
    /// Mundane mode: true for empty space.
    floor: Vec<Vec<bool>>,
}

struct Schematic {
    rooms: BTreeMap<char, Room>,
    template_size: usize,
    floor_size: usize,
}

fn parse(input: &str) -> Result<Schematic> {
    let mut rooms = BTreeMap::new();
    let lines: Vec<&str> = input.lines().map(str::trim).collect();
    let mut blocks = lines.split(|line| line.is_empty()).filter(|block| !block.is_empty());
    while let Some(header) = blocks.next() {
        let name = match header {
            [line] => line.strip_prefix("Room \"").and_then(|rest| rest.strip_suffix("\":")),
            _ => None,
        };
        let mut letters = name.unwrap_or_default().chars();
        let (Some(name), None) = (letters.next(), letters.next()) else {
            return Err(format!("expected a room name, found {:?}", header[0]).into());
        };
        let template = blocks.next().ok_or("a room has no template")?;
        let floor = blocks.next().ok_or("a room has no floor plan")?;
        if let Some(c) = floor.iter().flat_map(|row| row.chars()).find(|c| !"#.".contains(*c)) {
            return Err(format!("unknown floor character {c:?} in room {name}").into());
        }
        let room = Room {
            template: template.iter().map(|row| row.chars().collect()).collect(),
            floor: floor.iter().map(|row| row.chars().map(|c| c == '.').collect()).collect(),
        };
        if rooms.insert(name, room).is_some() {
            return Err(format!("room {name} is described twice").into());
        }
    }

    let first = rooms.values().next().ok_or("the schematic is empty")?;
    let (template_size, floor_size) = (first.template.len(), first.floor.len());
    for (name, room) in &rooms {
        let square = room.template.len() == template_size
            && room.template.iter().all(|row| row.len() == template_size)
            && room.floor.len() == floor_size
            && room.floor.iter().all(|row| row.len() == floor_size);
        if !square {
            return Err(format!("room {name} does not have the expected size").into());
        }
        if let Some(other) = room.template.iter().flatten().find(|c| !rooms.contains_key(c)) {
            return Err(format!("room {name} uses unknown room {other}").into());
        }
    }
    Ok(Schematic { rooms, template_size, floor_size })
}

/// Passages through a single room in mundane mode (breadth-first search).
fn mundane_passages(floor: &[Vec<bool>]) -> Vec<Passage> {
    let last = floor.len() - 1;
    let mut doors = Vec::new();
    for i in 0..=last {
        for (side, x, y) in [
            (Side::Top, i, 0),
            (Side::Bottom, i, last),
            (Side::Left, 0, i),
            (Side::Right, last, i),
        ] {
            if floor[y][x] {
                doors.push((Door { side, offset: i as Tiles }, (x, y)));
            }
        }
    }

    let mut passages = Vec::new();
    for (index, &(from, start)) in doors.iter().enumerate() {
        let mut distance = HashMap::from([(start, 0)]);
        let mut queue = VecDeque::from([start]);
        while let Some((x, y)) = queue.pop_front() {
            let steps = distance[&(x, y)] + 1;
            for (nx, ny) in [
                (x, y.wrapping_sub(1)),
                (x, y + 1),
                (x.wrapping_sub(1), y),
                (x + 1, y),
            ] {
                let open = floor.get(ny).and_then(|row| row.get(nx)) == Some(&true);
                if open && !distance.contains_key(&(nx, ny)) {
                    distance.insert((nx, ny), steps);
                    queue.push_back((nx, ny));
                }
            }
        }
        for &(to, end) in &doors[index + 1..] {
            if let Some(&steps) = distance.get(&end) {
                passages.push(Passage { from, to, steps });
            }
        }
    }
    passages
}

/// A place where a path crosses a wall line between two areas, or an outer wall.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct Crossing {
    /// Whether the wall line runs from left to right.
    horizontal: bool,
    /// Number of the wall line; 0 is the top or left outer wall.
    line: usize,
    offset: Tiles,
}

/// Passages through a template filled with areas whose passages are known.
/// `size` is the width and height of one such area in tiles.
fn combine(
    template: &[Vec<char>],
    areas: &BTreeMap<char, Vec<Passage>>,
    size: Tiles,
) -> Vec<Passage> {
    let last = template.len();

    // Each passage becomes a link between the crossings at its two ends. It
    // costs one step extra, for stepping through the wall line at its end.
    let mut links: HashMap<Crossing, Vec<(Crossing, Tiles)>> = HashMap::new();
    for (y, row) in template.iter().enumerate() {
        for (x, name) in row.iter().enumerate() {
            let crossing = |door: Door| {
                let (horizontal, line, along) = match door.side {
                    Side::Top => (true, y, x),
                    Side::Bottom => (true, y + 1, x),
                    Side::Left => (false, x, y),
                    Side::Right => (false, x + 1, y),
                };
                Crossing { horizontal, line, offset: along as Tiles * size + door.offset }
            };
            for passage in &areas[name] {
                let (a, b) = (crossing(passage.from), crossing(passage.to));
                links.entry(a).or_default().push((b, passage.steps + 1));
                links.entry(b).or_default().push((a, passage.steps + 1));
            }
        }
    }

    let outer_door = |crossing: &Crossing| {
        let side = match (crossing.horizontal, crossing.line) {
            (true, 0) => Side::Top,
            (true, line) if line == last => Side::Bottom,
            (false, 0) => Side::Left,
            (false, line) if line == last => Side::Right,
            _ => return None,
        };
        Some(Door { side, offset: crossing.offset })
    };

    let mut passages = Vec::new();
    for (&start, from) in links.keys().filter_map(|c| Some((c, outer_door(c)?))) {
        for (end, cost) in distances(&links, start) {
            match outer_door(&end) {
                // Every pair is found from both ends; keep it once. The last
                // room has no wall line to step through, hence the - 1.
                Some(to) if from < to => passages.push(Passage { from, to, steps: cost - 1 }),
                _ => {}
            }
        }
    }
    passages
}

/// Lowest cost from one crossing to every other one (Dijkstra's algorithm).
fn distances(
    links: &HashMap<Crossing, Vec<(Crossing, Tiles)>>,
    start: Crossing,
) -> HashMap<Crossing, Tiles> {
    let mut best = HashMap::from([(start, 0)]);
    let mut queue = BinaryHeap::from([Reverse((0, start))]);
    while let Some(Reverse((cost, crossing))) = queue.pop() {
        if best[&crossing] < cost {
            continue;
        }
        for &(next, extra) in &links[&crossing] {
            let next_cost = cost + extra;
            if best.get(&next).is_none_or(|&known| next_cost < known) {
                best.insert(next, next_cost);
                queue.push(Reverse((next_cost, next)));
            }
        }
    }
    best
}

/// Width of the expanded map in tiles, or `None` if the number of tiles in the
/// whole map is too large to count.
fn map_side(schematic: &Schematic, levels: u32) -> Option<Tiles> {
    let side = (schematic.template_size as Tiles)
        .checked_pow(levels)?
        .checked_mul(schematic.floor_size as Tiles)?;
    side.checked_mul(side).map(|_| side)
}

/// Fewest steps from the leftmost to the rightmost column of the workshop.
///
/// The full map is far too large to build. Instead, this works out the passages
/// through every room type in mundane mode, then through templates filled with
/// those rooms, then through templates filled with those templates, and so on.
fn fewest_steps(schematic: &Schematic, expansions: u32) -> Result<Tiles> {
    // The starting template itself is one more level on top of the expansions.
    let levels = expansions + 1;
    map_side(schematic, levels).ok_or("the expanded map is too large")?;

    let mut areas: BTreeMap<char, Vec<Passage>> = schematic
        .rooms
        .iter()
        .map(|(&name, room)| (name, mundane_passages(&room.floor)))
        .collect();
    let mut size = schematic.floor_size as Tiles;
    for _ in 0..levels {
        areas = schematic
            .rooms
            .iter()
            .map(|(&name, room)| (name, combine(&room.template, &areas, size)))
            .collect();
        size *= schematic.template_size as Tiles;
    }

    areas
        .get(&START_ROOM)
        .ok_or("the schematic has no room T")?
        .iter()
        .filter(|passage| (passage.from.side, passage.to.side) == (Side::Left, Side::Right))
        .map(|passage| passage.steps)
        .min()
        .ok_or_else(|| "the receiving department cannot be reached".into())
}

fn part1(schematic: &Schematic) -> Result<Tiles> {
    fewest_steps(schematic, EXPANSIONS)
}

fn main() -> Result<()> {
    let path = env::args().nth(1).unwrap_or_else(|| "input.txt".into());
    let input = fs::read_to_string(&path).map_err(|e| format!("cannot read {path}: {e}"))?;
    let schematic = parse(&input)?;
    println!("Part 1: {}", part1(&schematic)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str = r##"
Room "T":

92tt9
2929t
TTt2T
ttt29
99t9t

##.##
##..#
..#..
#...#
##.##

Room "t":

t9tt9
9t2tt
t9t9t
tt22t
9tt29

##.##
##..#
..#..
#..##
##.##

Room "9":

92229
ttt9t
t2ttt
t9t29
9tt9t

##.##
###.#
..#..
#.###
##.##

Room "2":

92299
222t2
222t2
9t222
29229

##.##
#..##
..#..
##..#
##.##
"##;

    /// Builds the whole map and searches it tile by tile.
    fn search_full_map(schematic: &Schematic, expansions: u32) -> Option<Tiles> {
        let expand = |map: Vec<Vec<char>>| -> Vec<Vec<char>> {
            map.iter()
                .flat_map(|row| {
                    (0..schematic.template_size).map(move |y| {
                        row.iter().flat_map(|c| schematic.rooms[c].template[y].clone()).collect()
                    })
                })
                .collect()
        };
        let mut map = schematic.rooms[&START_ROOM].template.clone();
        for _ in 0..expansions {
            map = expand(map);
        }
        let floor: Vec<Vec<bool>> = map
            .iter()
            .flat_map(|row| {
                (0..schematic.floor_size).map(move |y| {
                    row.iter().flat_map(|c| schematic.rooms[c].floor[y].clone()).collect()
                })
            })
            .collect();

        let mut seen = vec![vec![false; floor.len()]; floor.len()];
        let mut queue = VecDeque::new();
        for y in (0..floor.len()).filter(|&y| floor[y][0]) {
            seen[y][0] = true;
            queue.push_back((0, y, 0));
        }
        while let Some((x, y, steps)) = queue.pop_front() {
            if x + 1 == floor.len() {
                return Some(steps);
            }
            for (nx, ny) in
                [(x, y.wrapping_sub(1)), (x, y + 1), (x.wrapping_sub(1), y), (x + 1, y)]
            {
                if ny < floor.len() && nx < floor.len() && floor[ny][nx] && !seen[ny][nx] {
                    seen[ny][nx] = true;
                    queue.push_back((nx, ny, steps + 1));
                }
            }
        }
        None
    }

    #[test]
    fn example_without_expansion() {
        assert_eq!(fewest_steps(&parse(EXAMPLE).unwrap(), 0).unwrap(), 40);
    }

    #[test]
    fn example_part1() {
        assert_eq!(part1(&parse(EXAMPLE).unwrap()).unwrap(), 19_472_200);
    }

    #[test]
    fn matches_full_map() {
        let schematic = parse(EXAMPLE).unwrap();
        for expansions in 0..=3 {
            let expected = search_full_map(&schematic, expansions);
            assert_eq!(fewest_steps(&schematic, expansions).ok(), expected, "{expansions}");
        }
    }

    #[test]
    fn accepts_large_templates() {
        // 13 x 13 rooms per template: over 10^10 rooms in each direction.
        let template = vec!["T".repeat(13); 13].join("\n");
        let schematic = parse(&format!("Room \"T\":\n\n{template}\n\n#.#\n...\n#.#")).unwrap();
        assert!(fewest_steps(&schematic, 0).is_ok());
        assert!(map_side(&schematic, EXPANSIONS + 1).is_some());
    }

    #[test]
    fn rejects_bad_schematics() {
        for input in [
            "",
            "Room \"T\":\n\nTT\nTT",
            "Room \"T\":\n\nTx\nTT\n\n..\n..",
            "Room \"T\":\n\nTT\nTT\n\n..\n.",
        ] {
            assert!(parse(input).is_err(), "{input}");
        }
    }
}
