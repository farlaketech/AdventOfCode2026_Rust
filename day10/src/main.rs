use std::{
    collections::{HashMap, VecDeque},
    env,
    error::Error,
    fs,
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// One region of the map. Tiles outside a row count as crystals.
struct Region {
    open: Vec<Vec<bool>>,
    robots: Vec<(usize, usize)>,
    shelters: Vec<(usize, usize)>,
}

fn parse_region(rows: &[&str]) -> Result<Region> {
    let mut region = Region { open: Vec::new(), robots: Vec::new(), shelters: Vec::new() };
    for (y, row) in rows.iter().enumerate() {
        let mut open = Vec::new();
        for (x, tile) in row.chars().enumerate() {
            match tile {
                '#' | '.' => {}
                '@' => region.robots.push((x, y)),
                'S' => region.shelters.push((x, y)),
                _ => return Err(format!("unknown map character {tile:?}").into()),
            }
            open.push(tile != '#');
        }
        region.open.push(open);
    }
    Ok(region)
}

fn parse(input: &str) -> Result<Vec<Region>> {
    let lines: Vec<&str> = input.lines().map(str::trim).collect();
    lines
        .split(|line| line.is_empty())
        .filter(|rows| !rows.is_empty())
        .map(parse_region)
        .collect()
}

impl Region {
    /// Steps from `start` to every shelter, ignoring other robots.
    /// `None` means that the shelter cannot be reached.
    fn shelter_distances(&self, start: (usize, usize)) -> Vec<Option<u64>> {
        let mut distance: Vec<Vec<Option<u64>>> =
            self.open.iter().map(|row| vec![None; row.len()]).collect();
        distance[start.1][start.0] = Some(0);
        let mut queue = VecDeque::from([(start, 0)]);
        while let Some(((x, y), steps)) = queue.pop_front() {
            // Coordinates wrap below 0 and are then outside the map.
            for (nx, ny) in [
                (x, y.wrapping_sub(1)),
                (x, y + 1),
                (x.wrapping_sub(1), y),
                (x + 1, y),
            ] {
                let open = self.open.get(ny).and_then(|row| row.get(nx)) == Some(&true);
                if open && distance[ny][nx].is_none() {
                    distance[ny][nx] = Some(steps + 1);
                    queue.push_back(((nx, ny), steps + 1));
                }
            }
        }
        self.shelters.iter().map(|&(x, y)| distance[y][x]).collect()
    }

    /// Fewest instructions that bring every robot to its own shelter.
    ///
    /// Robots never cost each other extra steps. If one is in the way of
    /// another, they can swap destinations: the one in front continues along
    /// the route and the one behind takes over what the first had left to do.
    /// So only the cheapest way to pair robots with shelters matters.
    fn fewest_instructions(&self) -> Result<u64> {
        let costs: Vec<Vec<Option<u64>>> =
            self.robots.iter().map(|&robot| self.shelter_distances(robot)).collect();
        cheapest_assignment(&costs, self.shelters.len())
            .ok_or_else(|| "not every robot can reach its own shelter".into())
    }
}

/// Lowest total cost of giving every row its own column (Hungarian algorithm).
/// `None` entries cannot be used; the result is `None` if no assignment exists.
fn cheapest_assignment(costs: &[Vec<Option<u64>>], columns: usize) -> Option<u64> {
    /// Stands for "impossible": far above any real total.
    const BLOCKED: i64 = 1 << 40;
    let rows = costs.len();
    if rows > columns {
        return None;
    }
    let cost = |row: usize, column: usize| {
        costs[row - 1][column - 1].map_or(BLOCKED, |steps| steps as i64)
    };

    // Rows and columns count from 1; column 0 holds the row being added.
    let mut row_potential = vec![0; rows + 1];
    let mut column_potential = vec![0; columns + 1];
    let mut row_of = vec![0; columns + 1];
    for row in 1..=rows {
        row_of[0] = row;
        let mut current = 0;
        let mut slack = vec![i64::MAX; columns + 1];
        let mut previous = vec![0; columns + 1];
        let mut visited = vec![false; columns + 1];

        // Grow a tree of zero-slack pairs until it reaches a free column.
        while row_of[current] != 0 {
            visited[current] = true;
            let current_row = row_of[current];
            let mut delta = i64::MAX;
            let mut next = 0;
            for column in (1..=columns).filter(|&c| !visited[c]) {
                let reduced = cost(current_row, column)
                    - row_potential[current_row]
                    - column_potential[column];
                if reduced < slack[column] {
                    slack[column] = reduced;
                    previous[column] = current;
                }
                if slack[column] < delta {
                    delta = slack[column];
                    next = column;
                }
            }
            for column in 0..=columns {
                if visited[column] {
                    row_potential[row_of[column]] += delta;
                    column_potential[column] -= delta;
                } else if column > 0 {
                    slack[column] -= delta;
                }
            }
            current = next;
        }

        // Shift the assignments along the path back to the new row.
        while current != 0 {
            row_of[current] = row_of[previous[current]];
            current = previous[current];
        }
    }

    (1..=columns)
        .filter(|&column| row_of[column] != 0)
        .map(|column| costs[row_of[column] - 1][column - 1])
        .sum()
}

/// The closed-off part of a region in which one robot moves.
struct Area {
    /// Cell reached from each cell for up, down, left and right.
    /// A robot that cannot move stays where it is.
    moves: Vec<[u16; 4]>,
    /// The reverse: cells from which an instruction leads to this cell.
    origins: Vec<[Vec<u16>; 4]>,
    is_shelter: Vec<bool>,
}

impl Region {
    /// Explores the area around a robot, which starts at cell 0.
    fn area(&self, robot: (usize, usize)) -> Result<Area> {
        let mut cells = vec![robot];
        let mut cell_at = HashMap::from([(robot, 0u16)]);
        let mut moves = Vec::new();
        while let Some(&(x, y)) = cells.get(moves.len()) {
            let here = moves.len() as u16;
            let mut targets = [here; 4];
            let neighbours = [
                (x, y.wrapping_sub(1)),
                (x, y + 1),
                (x.wrapping_sub(1), y),
                (x + 1, y),
            ];
            for (target, (nx, ny)) in targets.iter_mut().zip(neighbours) {
                if self.open.get(ny).and_then(|row| row.get(nx)) == Some(&true) {
                    let next = u16::try_from(cells.len())?;
                    *target = *cell_at.entry((nx, ny)).or_insert_with(|| {
                        cells.push((nx, ny));
                        next
                    });
                }
            }
            moves.push(targets);
        }

        if self.robots.iter().filter(|robot| cell_at.contains_key(robot)).count() > 1 {
            return Err("broadcast mode needs a separate area for every robot".into());
        }
        let mut origins = vec![[const { Vec::new() }; 4]; cells.len()];
        for (from, targets) in moves.iter().enumerate() {
            for (direction, &to) in targets.iter().enumerate() {
                origins[to as usize][direction].push(from as u16);
            }
        }
        let is_shelter = cells.iter().map(|cell| self.shelters.contains(cell)).collect();
        Ok(Area { moves, origins, is_shelter })
    }

    /// Fewest instructions if every instruction goes to all robots (A* search).
    ///
    /// The estimate is the largest number of instructions that any group of
    /// robots needs on its own. The whole region never needs fewer than that,
    /// so the first complete solution found is the shortest.
    fn fewest_broadcasts(&self) -> Result<u64> {
        let areas: Vec<Area> =
            self.robots.iter().map(|&robot| self.area(robot)).collect::<Result<_>>()?;
        let groups = Group::cover(&areas);
        let estimate = |state: &[u16]| {
            groups.iter().map(|group| group.distance(state)).max().unwrap_or(0)
        };
        let unreachable = || "the robots cannot all be in a shelter at the same time".into();

        let start: Box<[u16]> = vec![0; areas.len()].into();
        let first = estimate(&start);
        if first == UNREACHABLE {
            return Err(unreachable());
        }

        // open[t] holds states that may be part of a solution of t steps. The
        // newest is tried first, because it is usually the furthest along.
        let mut best = HashMap::from([(start.clone(), 0)]);
        let mut open: Vec<Vec<(Box<[u16]>, usize)>> = vec![Vec::new(); usize::from(first)];
        open.push(vec![(start, 0)]);
        let mut total = usize::from(first);
        while total < open.len() {
            let Some((state, steps)) = open[total].pop() else {
                total += 1;
                continue;
            };
            if best[&state] < steps {
                continue;
            }
            if state.iter().zip(&areas).all(|(&cell, area)| area.is_shelter[cell as usize]) {
                return Ok(steps as u64);
            }
            for direction in 0..4 {
                let next: Box<[u16]> = state
                    .iter()
                    .zip(&areas)
                    .map(|(&cell, area)| area.moves[cell as usize][direction])
                    .collect();
                let remaining = estimate(&next);
                let known = best.get(&next).copied().unwrap_or(usize::MAX);
                if remaining == UNREACHABLE || known <= steps + 1 {
                    continue;
                }
                let next_total = steps + 1 + usize::from(remaining);
                if open.len() <= next_total {
                    open.resize(next_total + 1, Vec::new());
                }
                best.insert(next.clone(), steps + 1);
                open[next_total].push((next, steps + 1));
            }
        }
        Err(unreachable())
    }
}

const UNREACHABLE: u16 = u16::MAX;

/// Exact distances for a few robots of a region, ignoring the others.
struct Group {
    /// Robots with the factor of their cell in the table index.
    robots: Vec<(usize, usize)>,
    /// Instructions needed to bring this group to its shelters at once.
    table: Vec<u16>,
}

impl Group {
    /// Divides the robots into groups that are as large as the table allows.
    fn cover(areas: &[Area]) -> Vec<Self> {
        const MAX_TABLE: usize = 3_000_000;
        let mut groups = Vec::new();
        let mut robots = Vec::new();
        let mut size = 1;
        for (robot, area) in areas.iter().enumerate() {
            let cells = area.moves.len();
            if !robots.is_empty() && size * cells > MAX_TABLE {
                groups.push(Self::new(std::mem::take(&mut robots), size, areas));
                size = 1;
            }
            robots.push((robot, size));
            size *= cells;
        }
        if !robots.is_empty() {
            groups.push(Self::new(robots, size, areas));
        }
        groups
    }

    /// Fills the table by searching backwards from the shelters.
    fn new(robots: Vec<(usize, usize)>, size: usize, areas: &[Area]) -> Self {
        let mut table = vec![UNREACHABLE; size];
        let mut frontier = vec![0];
        for &(robot, factor) in &robots {
            let shelters = &areas[robot].is_shelter;
            frontier = frontier
                .iter()
                .flat_map(|&index| {
                    let cells = (0..shelters.len()).filter(|&cell| shelters[cell]);
                    cells.map(move |cell| index + cell * factor)
                })
                .collect();
        }
        for &index in &frontier {
            table[index] = 0;
        }

        let (mut origins, mut combined) = (Vec::new(), Vec::new());
        let mut distance = 0;
        while !frontier.is_empty() {
            distance += 1;
            let mut next = Vec::new();
            for index in frontier {
                for direction in 0..4 {
                    // All combinations of cells the robots can have come from.
                    origins.clear();
                    origins.push(0);
                    for &(robot, factor) in &robots {
                        let area = &areas[robot];
                        let cell = index / factor % area.moves.len();
                        let from = &area.origins[cell][direction];
                        combined.clear();
                        for &cell in from {
                            combined.extend(origins.iter().map(|o| o + cell as usize * factor));
                        }
                        std::mem::swap(&mut origins, &mut combined);
                    }
                    for &origin in &origins {
                        if table[origin] == UNREACHABLE {
                            table[origin] = distance;
                            next.push(origin);
                        }
                    }
                }
            }
            frontier = next;
        }
        Self { robots, table }
    }

    fn distance(&self, state: &[u16]) -> u16 {
        let index: usize =
            self.robots.iter().map(|&(robot, factor)| state[robot] as usize * factor).sum();
        self.table[index]
    }
}

/// Product of a result for every region.
fn product(regions: &[Region], fewest: impl Fn(&Region) -> Result<u64>) -> Result<u64> {
    regions.iter().try_fold(1u64, |product, region| {
        product
            .checked_mul(fewest(region)?)
            .ok_or_else(|| "product does not fit in a u64".into())
    })
}

/// Instructions go to one robot at a time.
fn part1(regions: &[Region]) -> Result<u64> {
    product(regions, Region::fewest_instructions)
}

/// Instructions go to all robots at once.
fn part2(regions: &[Region]) -> Result<u64> {
    product(regions, Region::fewest_broadcasts)
}

fn main() -> Result<()> {
    let path = env::args().nth(1).unwrap_or_else(|| "input.txt".into());
    let input = fs::read_to_string(&path).map_err(|e| format!("cannot read {path}: {e}"))?;
    let regions = parse(&input)?;
    println!("Part 1: {}", part1(&regions)?);
    println!("Part 2: {}", part2(&regions)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str = "\
###################
#@#...#@....#@....#
#.#.#.#.###.#.#####
#...#.#.#.#.#.#...#
#.#####.#.#.#.#.#.#
#....S#...#S#...#S#
###################

#########################
#@..#.#@....#@..#.#@....#
#.###.#.#####.#.#.#####.#
#.....#.#...#.#.#.#.#...#
#####.#.#.###.###.#.#.###
#....S#....S#....S#....S#
#########################

#########################
#@..#...#@....#.#@......#
#.#.#.#.#.#####.#.#.#####
#.#...#.#.#.....#.#.....#
#.#######.#.###.#.#####.#
#...#...#.#...#.#.#...#.#
#.#.#.###.###.#.#.###.#.#
#.#....S#.....#S#...#..S#
#########################
";

    #[test]
    fn example_regions() {
        let fewest: Vec<u64> = parse(EXAMPLE)
            .unwrap()
            .iter()
            .map(|region| region.fewest_instructions().unwrap())
            .collect();
        assert_eq!(fewest, [28, 36, 48]);
    }

    #[test]
    fn example_part1() {
        assert_eq!(part1(&parse(EXAMPLE).unwrap()).unwrap(), 48_384);
    }

    #[test]
    fn example_part2() {
        let regions = parse(EXAMPLE).unwrap();
        let fewest: Vec<u64> =
            regions.iter().map(|region| region.fewest_broadcasts().unwrap()).collect();
        assert_eq!(fewest, [21, 16, 34]);
        assert_eq!(part2(&regions).unwrap(), 11_424);
    }

    #[test]
    fn broadcast_reports_errors() {
        // Robots in identical corridors always stay lined up, so they can never
        // reach shelters in different columns at the same time.
        assert!(part2(&parse("@.S\n###\n@S.").unwrap()).is_err());
        assert!(part2(&parse("@.\n##\n@#S").unwrap()).is_err());
        // Robots that share an area are not supported.
        assert!(part2(&parse("@@.SS").unwrap()).is_err());
    }

    #[test]
    fn nearest_shelter_is_not_always_best() {
        // The right robot is nearest to the left shelter (1 step), but taking it
        // leaves 7 steps for the left robot: 8 in total instead of 2 + 4.
        let regions = parse("#@.S@...S#").unwrap();
        assert_eq!(regions[0].fewest_instructions().unwrap(), 6);
    }

    #[test]
    fn robots_in_a_corridor_swap_destinations() {
        let regions = parse("@@.SS").unwrap();
        assert_eq!(regions[0].fewest_instructions().unwrap(), 6);
    }

    #[test]
    fn rejects_unsolvable_regions() {
        for input in ["@#S", "@@S", "@.S#@.#S"] {
            assert!(part1(&parse(input).unwrap()).is_err(), "{input}");
        }
        assert!(parse("@.x").is_err());
    }
}
