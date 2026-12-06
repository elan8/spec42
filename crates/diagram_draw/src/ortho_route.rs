//! An orthogonal route between two boxes that goes around the other boxes.
//!
//! A layout that places boxes by containment (a decomposition tree, the states of a nested
//! machine) leaves the lines that are not part of that structure to be drawn afterwards: a
//! typing or specialization line between two boxes of a tree, a transition between a nested
//! state and one outside it. Drawn straight, such a line runs through whatever stands between
//! its ends. This routes it along the gaps instead.
//!
//! The route is the cheapest path over the grid spanned by the edges of every box, each grown by
//! a clearance, where a bend costs as much as a detour of [`BEND_COST`]. It leaves and enters a
//! box at the middle of a side. Everything here is geometry.

use std::cmp::Ordering;
use std::collections::BinaryHeap;

/// A box as `(x, y, width, height)`.
pub(crate) type Rect = (f64, f64, f64, f64);
pub(crate) type Point = (f64, f64);

/// What a bend costs, in pixels of extra length. High enough that a route prefers a longer
/// straight run to a staircase.
const BEND_COST: f64 = 40.0;
/// What a pixel of route inside a [`Border`] costs, so that a route leaves the containers of its
/// ends by the shortest way rather than running inside them.
const INSIDE_COST: f64 = 2.0;
/// Routing is skipped for a diagram with more boxes than this; the grid grows with their square.
pub(crate) const MAX_BOXES: usize = 160;

#[derive(Clone, Copy, PartialEq)]
struct Visit {
    cost: f64,
    node: usize,
    /// 0 horizontal, 1 vertical.
    axis: usize,
}

impl Eq for Visit {}

impl Ord for Visit {
    fn cmp(&self, other: &Self) -> Ordering {
        // A min-heap on cost; ties by node and axis so that the result does not depend on
        // insertion order.
        other
            .cost
            .total_cmp(&self.cost)
            .then(other.node.cmp(&self.node))
            .then(other.axis.cmp(&self.axis))
    }
}

impl PartialOrd for Visit {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn grown(rect: Rect, by: f64) -> Rect {
    (
        rect.0 - by,
        rect.1 - by,
        rect.2 + 2.0 * by,
        rect.3 + 2.0 * by,
    )
}

/// The middle of each side of `rect` with the point `clearance` outside it, and the axis the
/// line runs along there.
fn ports(rect: Rect, clearance: f64) -> [(Point, Point, usize); 4] {
    let (x, y, width, height) = rect;
    let (cx, cy) = (x + width / 2.0, y + height / 2.0);
    [
        ((cx, y), (cx, y - clearance), 1),
        ((cx, y + height), (cx, y + height + clearance), 1),
        ((x, cy), (x - clearance, cy), 0),
        ((x + width, cy), (x + width + clearance, cy), 0),
    ]
}

/// A route from a side of `from` to a side of `to` that keeps `clearance` away from every box
/// in `boxes` (which may include the two ends). `None` when the diagram is too large to route
/// or no such route exists; the caller then draws its own direct line.
pub(crate) fn route(from: Rect, to: Rect, boxes: &[Rect], clearance: f64) -> Option<Vec<Point>> {
    if boxes.len() > MAX_BOXES {
        return None;
    }
    route_across(from, to, boxes, &[], clearance)
}

/// A container side a [`route_across`] may cross but not run along: its box, and the height of
/// the header under its top side, which a route crosses as well rather than running through it.
pub(crate) type Border = (Rect, f64);

/// A [`route`] that may cross the sides of the boxes in `borders`, such as the containers the
/// ends are nested in, but never runs along one closer than `clearance`, where the line would
/// merge with the side, nor through a header.
pub(crate) fn route_across(
    from: Rect,
    to: Rect,
    boxes: &[Rect],
    borders: &[Border],
    clearance: f64,
) -> Option<Vec<Point>> {
    if boxes.len() + borders.len() > MAX_BOXES {
        return None;
    }
    let mut all = boxes.to_vec();
    all.extend([from, to]);
    search(
        &ports(from, clearance),
        &ports(to, clearance),
        &all,
        borders,
        &[],
        clearance,
    )
}

/// Which way a line leaves or enters a [`pin_route`] end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Heading {
    Left,
    Right,
    /// The end stands on top of a box: the line leaves or arrives from above.
    Up,
    /// The end stands under a box: the line leaves or arrives from below.
    Down,
}

/// A route from the point `from` to the point `to`, such as between two parameter squares on the
/// sides of their actions, that keeps `clearance` away from every box in `boxes`. It leaves
/// `from` heading as given and enters `to` from the side `into` names: [`Heading::Left`] means it
/// arrives from the left. `None` when the diagram is too large to route or no route exists.
pub(crate) fn pin_route(
    from: Point,
    out_of: Heading,
    to: Point,
    into: Heading,
    boxes: &[Rect],
    clearance: f64,
) -> Option<Vec<Point>> {
    if boxes.len() > MAX_BOXES {
        return None;
    }
    let stub = |(x, y): Point, heading: Heading| match heading {
        Heading::Left => (x - clearance, y),
        Heading::Right => (x + clearance, y),
        Heading::Up => (x, y - clearance),
        Heading::Down => (x, y + clearance),
    };
    // The first and last runs are horizontal from a side, vertical from a top or bottom.
    let axis = |heading: Heading| match heading {
        Heading::Left | Heading::Right => 0,
        Heading::Up | Heading::Down => 1,
    };
    let start = (from, stub(from, out_of), axis(out_of));
    let end = (to, stub(to, into), axis(into));
    // A line one more clearance out from each end, so that the route can turn into the last
    // stretch even where no box stands further out.
    let beyond = [stub(start.1, out_of), stub(end.1, into)];
    search(&[start], &[end], boxes, &[], &beyond, clearance)
}

/// The cheapest route from one of `starts` to one of `ends`: each is a point on a box, the point
/// `clearance` out from it, and the axis of the line there. A route may cross the sides of
/// `borders` but not run along them. `extra` adds grid lines through further points.
fn search(
    starts: &[(Point, Point, usize)],
    ends: &[(Point, Point, usize)],
    boxes: &[Rect],
    borders: &[Border],
    extra: &[Point],
    clearance: f64,
) -> Option<Vec<Point>> {
    // A line may run along the grown edge of a box, not inside it.
    let blocked: Vec<Rect> = boxes
        .iter()
        .map(|rect| grown(*rect, clearance - 0.5))
        .collect();

    let mut xs: Vec<f64> = Vec::new();
    let mut ys: Vec<f64> = Vec::new();
    for rect in boxes {
        let outer = grown(*rect, clearance);
        xs.extend([outer.0, outer.0 + outer.2]);
        ys.extend([outer.1, outer.1 + outer.3]);
    }
    // Lines just clear of each side of a border, on both sides of it.
    for ((x, y, width, height), header) in borders {
        xs.extend([
            x - clearance,
            x + clearance,
            x + width - clearance,
            x + width + clearance,
        ]);
        ys.extend([
            y - clearance,
            y + header + clearance,
            y + height - clearance,
            y + height + clearance,
        ]);
    }
    for point in starts
        .iter()
        .chain(ends)
        .map(|(_, stub, _)| stub)
        .chain(extra)
    {
        xs.push(point.0);
        ys.push(point.1);
    }
    for values in [&mut xs, &mut ys] {
        values.sort_by(f64::total_cmp);
        values.dedup_by(|a, b| (*a - *b).abs() < 0.01);
    }
    let index_of = |values: &[f64], value: f64| {
        values
            .iter()
            .position(|candidate| (candidate - value).abs() < 0.01)
    };
    let columns = xs.len();
    let node = |column: usize, row: usize| row * columns + column;
    let inside = |x: f64, y: f64| {
        blocked
            .iter()
            .any(|(bx, by, width, height)| x > *bx && x < bx + width && y > *by && y < by + height)
    };
    // Whether the straight run between two neighbouring grid points passes through a box, or
    // runs along the side of a border.
    let near = clearance - 0.5;
    let crosses = |a: Point, b: Point| {
        let (left, right) = (a.0.min(b.0), a.0.max(b.0));
        let (top, bottom) = (a.1.min(b.1), a.1.max(b.1));
        let horizontal = (a.1 - b.1).abs() < 0.01;
        blocked.iter().any(|(bx, by, width, height)| {
            if horizontal {
                a.1 > *by && a.1 < by + height && left < bx + width && right > *bx
            } else {
                a.0 > *bx && a.0 < bx + width && top < by + height && bottom > *by
            }
        }) || borders.iter().any(|((bx, by, width, height), header)| {
            if horizontal {
                let along_top = a.1 > by - near && a.1 < by + header + near;
                (along_top || (a.1 - (by + height)).abs() < near)
                    && left < bx + width + near
                    && right > bx - near
            } else {
                [*bx, bx + width]
                    .iter()
                    .any(|side| (a.0 - side).abs() < near)
                    && top < by + height + near
                    && bottom > by - near
            }
        })
    };

    let count = columns * ys.len();
    let mut best = vec![[f64::INFINITY; 2]; count];
    let mut previous: Vec<[Option<(usize, usize)>; 2]> = vec![[None; 2]; count];
    let mut queue = BinaryHeap::new();
    for (_, stub, axis) in starts {
        if inside(stub.0, stub.1) {
            continue;
        }
        let (Some(column), Some(row)) = (index_of(&xs, stub.0), index_of(&ys, stub.1)) else {
            continue;
        };
        let start = node(column, row);
        if best[start][*axis] > 0.0 {
            best[start][*axis] = 0.0;
            queue.push(Visit {
                cost: 0.0,
                node: start,
                axis: *axis,
            });
        }
    }
    let goals: Vec<(usize, usize, Point)> = ends
        .iter()
        .filter(|(_, stub, _)| !inside(stub.0, stub.1))
        .filter_map(|(port, stub, axis)| {
            Some((
                node(index_of(&xs, stub.0)?, index_of(&ys, stub.1)?),
                *axis,
                *port,
            ))
        })
        .collect();

    let mut reached: Option<(usize, usize, Point)> = None;
    while let Some(Visit {
        cost,
        node: at,
        axis,
    }) = queue.pop()
    {
        if cost > best[at][axis] {
            continue;
        }
        // A route ends where it can run straight into the side of the target.
        if let Some((_, _, port)) = goals
            .iter()
            .find(|(goal, goal_axis, _)| *goal == at && *goal_axis == axis)
        {
            reached = Some((at, axis, *port));
            break;
        }
        let (column, row) = (at % columns, at / columns);
        let here = (xs[column], ys[row]);
        let mut neighbours = Vec::with_capacity(4);
        if column > 0 {
            neighbours.push((column - 1, row, 0));
        }
        if column + 1 < columns {
            neighbours.push((column + 1, row, 0));
        }
        if row > 0 {
            neighbours.push((column, row - 1, 1));
        }
        if row + 1 < ys.len() {
            neighbours.push((column, row + 1, 1));
        }
        for (next_column, next_row, next_axis) in neighbours {
            let there = (xs[next_column], ys[next_row]);
            if inside(there.0, there.1) || crosses(here, there) {
                continue;
            }
            let middle = ((here.0 + there.0) / 2.0, (here.1 + there.1) / 2.0);
            let enclosed = borders.iter().any(|((bx, by, width, height), _)| {
                middle.0 > *bx && middle.0 < bx + width && middle.1 > *by && middle.1 < by + height
            });
            let step = ((there.0 - here.0).abs() + (there.1 - here.1).abs())
                * if enclosed { INSIDE_COST } else { 1.0 };
            let next_cost = cost + step + if next_axis == axis { 0.0 } else { BEND_COST };
            let next = node(next_column, next_row);
            if next_cost < best[next][next_axis] {
                best[next][next_axis] = next_cost;
                previous[next][next_axis] = Some((at, axis));
                queue.push(Visit {
                    cost: next_cost,
                    node: next,
                    axis: next_axis,
                });
            }
        }
    }

    let (mut at, mut axis, end_port) = reached?;
    let mut points = vec![end_port];
    loop {
        points.push((xs[at % columns], ys[at / columns]));
        match previous[at][axis] {
            Some((before, before_axis)) => {
                at = before;
                axis = before_axis;
            }
            None => break,
        }
    }
    let first = *points.last()?;
    let start_port = starts
        .iter()
        .find(|(_, stub, _)| (stub.0 - first.0).abs() < 0.01 && (stub.1 - first.1).abs() < 0.01)
        .map(|(port, _, _)| *port)?;
    points.push(start_port);
    points.reverse();
    Some(simplified(points))
}

/// Drops the points that lie on a straight run between their neighbours.
/// A straight line between the sides of `from` and `to` that face each other, for when no route
/// is found.
pub(crate) fn direct(from: Rect, to: Rect) -> Vec<Point> {
    let centre = |(x, y, width, height): Rect| (x + width / 2.0, y + height / 2.0);
    let (a, b) = (centre(from), centre(to));
    let side = |(x, y, width, height): Rect, (cx, cy): Point, toward: Point| {
        let (dx, dy) = (toward.0 - cx, toward.1 - cy);
        if dx.abs() * height >= dy.abs() * width {
            (if dx >= 0.0 { x + width } else { x }, cy)
        } else {
            (cx, if dy >= 0.0 { y + height } else { y })
        }
    };
    vec![side(from, a, b), side(to, b, a)]
}

fn simplified(points: Vec<Point>) -> Vec<Point> {
    let mut out: Vec<Point> = Vec::with_capacity(points.len());
    for point in points {
        if let [.., before, last] = out.as_slice() {
            let same_x = (before.0 - last.0).abs() < 0.01 && (last.0 - point.0).abs() < 0.01;
            let same_y = (before.1 - last.1).abs() < 0.01 && (last.1 - point.1).abs() < 0.01;
            if same_x || same_y {
                out.pop();
            }
        }
        if out
            .last()
            .is_none_or(|last| (last.0 - point.0).abs() > 0.01 || (last.1 - point.1).abs() > 0.01)
        {
            out.push(point);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn passes_through(points: &[Point], rect: Rect) -> bool {
        points.windows(2).any(|pair| {
            let (a, b) = (pair[0], pair[1]);
            let (left, right) = (a.0.min(b.0), a.0.max(b.0));
            let (top, bottom) = (a.1.min(b.1), a.1.max(b.1));
            left < rect.0 + rect.2 && right > rect.0 && top < rect.1 + rect.3 && bottom > rect.1
        })
    }

    #[test]
    fn a_route_goes_around_the_box_between_its_ends() {
        let from = (0.0, 0.0, 100.0, 40.0);
        let to = (0.0, 200.0, 100.0, 40.0);
        let between = (-20.0, 90.0, 140.0, 40.0);
        let points = route(from, to, &[between], 10.0).expect("a route exists");
        assert!(!passes_through(&points, between), "{points:?}");
        // It leaves and enters at the middle of a side, and every run is horizontal or
        // vertical.
        assert!(ports(from, 10.0)
            .iter()
            .any(|(port, _, _)| *port == points[0]));
        assert!(ports(to, 10.0)
            .iter()
            .any(|(port, _, _)| *port == *points.last().unwrap()));
        assert!(points
            .windows(2)
            .all(|pair| pair[0].0 == pair[1].0 || pair[0].1 == pair[1].1));
    }

    #[test]
    fn an_unobstructed_route_is_one_straight_run() {
        let from = (0.0, 0.0, 100.0, 40.0);
        let to = (0.0, 200.0, 100.0, 40.0);
        let points = route(from, to, &[], 10.0).expect("a route exists");
        assert_eq!(points, vec![(50.0, 40.0), (50.0, 200.0)]);
    }

    #[test]
    fn the_same_boxes_give_the_same_route() {
        let from = (0.0, 0.0, 80.0, 40.0);
        let to = (300.0, 220.0, 80.0, 40.0);
        let boxes = [(120.0, 60.0, 120.0, 120.0), (40.0, 150.0, 60.0, 40.0)];
        let first = route(from, to, &boxes, 12.0);
        assert!(first.is_some());
        assert_eq!(first, route(from, to, &boxes, 12.0));
    }

    #[test]
    fn a_pin_route_leaves_and_enters_on_the_given_sides() {
        // An output square on the right of one action to an input square on the left of the
        // next one below it, with a third action in the way.
        let from = (100.0, 20.0);
        let to = (0.0, 220.0);
        let between = (-40.0, 100.0, 200.0, 40.0);
        let owners = [(-120.0, 0.0, 220.0, 40.0), (0.0, 200.0, 220.0, 40.0)];
        let boxes = [between, owners[0], owners[1]];
        let points = pin_route(from, Heading::Right, to, Heading::Left, &boxes, 10.0)
            .expect("a route exists");
        assert_eq!(points[0], from);
        assert_eq!(*points.last().unwrap(), to);
        assert!(points[1].0 > from.0, "{points:?}");
        assert!(points[points.len() - 2].0 < to.0, "{points:?}");
        assert!(!passes_through(&points, between), "{points:?}");
    }

    #[test]
    fn a_pin_route_reaches_a_pin_on_the_outermost_box() {
        // The target action is the leftmost box: nothing stands further out than its pin.
        let from = (620.0, 710.0);
        let to = (210.0, 960.0);
        let boxes = [(400.0, 688.0, 220.0, 68.0), (210.0, 938.0, 220.0, 68.0)];
        let points = pin_route(from, Heading::Right, to, Heading::Left, &boxes, 10.0)
            .expect("a route exists");
        assert!(points
            .windows(2)
            .all(|pair| pair[0].0 == pair[1].0 || pair[0].1 == pair[1].1));
        assert!(points[points.len() - 2].0 < to.0, "{points:?}");
    }

    #[test]
    fn a_route_crosses_a_border_but_does_not_run_along_it_or_through_its_header() {
        // A nested state at the bottom right of its container, to a state outside it whose
        // middle is level with the container's top.
        let container = (400.0, 109.0, 380.0, 160.0);
        let from = (680.0, 189.0, 120.0, 56.0);
        let to = (80.0, 80.0, 120.0, 56.0);
        let header = 52.0;
        let points =
            route_across(from, to, &[], &[(container, header)], 10.0).expect("a route exists");
        for pair in points.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            if (a.1 - b.1).abs() < 0.01 {
                let (left, right) = (a.0.min(b.0), a.0.max(b.0));
                let overlaps = left < container.0 + container.2 && right > container.0;
                let top = container.1;
                assert!(
                    !overlaps || a.1 <= top - 9.5 || a.1 >= top + header + 9.5,
                    "runs along the container's top or through its header: {points:?}"
                );
                let bottom = container.1 + container.3;
                assert!(
                    !overlaps || (a.1 - bottom).abs() >= 9.5,
                    "runs along the container's bottom: {points:?}"
                );
            }
        }
        // Without the border, it goes straight along the top.
        let unbounded = route(from, to, &[], 10.0).expect("a route exists");
        assert!(unbounded.iter().any(|point| (point.1 - 108.0).abs() < 0.01));
    }

    #[test]
    fn a_diagram_too_large_to_route_is_left_to_the_caller() {
        let boxes = vec![(0.0, 0.0, 1.0, 1.0); MAX_BOXES + 1];
        assert!(route(
            (0.0, 0.0, 10.0, 10.0),
            (50.0, 50.0, 10.0, 10.0),
            &boxes,
            5.0
        )
        .is_none());
    }
}
