//! The outline of a shape as points: the commands that the official drawings use, and no other.

use std::f64::consts::PI;

/// A point.
pub type Point = (f64, f64);

/// In how many lines a curve is cut: far more than the pixels of the largest image show.
const LINES: usize = 48;

/// The numbers and the letters of a path, one by one.
struct Words<'path> {
    left: &'path str,
}

impl Words<'_> {
    /// The next command; the one before when a number comes, which repeats it.
    fn command(&mut self, before: Option<char>) -> Option<char> {
        self.left = self.left.trim_start_matches([' ', ',']);
        let letter = self.left.chars().next()?;
        if letter.is_ascii_alphabetic() {
            self.left = &self.left[1..];
            return Some(letter);
        }
        before
    }

    fn number(&mut self) -> Result<f64, String> {
        self.left = self.left.trim_start_matches([' ', ',']);
        let mut has_point = false;
        let end = self.left.char_indices().find(|(place, letter)| match letter {
            '-' => *place > 0,
            '.' => std::mem::replace(&mut has_point, true),
            letter => !letter.is_ascii_digit(),
        });
        let (number, left) = self.left.split_at(end.map_or(self.left.len(), |(place, _)| place));
        self.left = left;
        number.parse().map_err(|_| format!("not a number: {number:?}"))
    }

    fn point(&mut self) -> Result<Point, String> {
        Ok((self.number()?, self.number()?))
    }
}

/// Add the arc of a circle of the radius `radius` from the last point to `end`, the short way or the long one.
fn arc(points: &mut Vec<Point>, radius: f64, (is_long, is_clockwise): (bool, bool), end: Point) {
    let Some(&start) = points.last() else { return };
    let half = ((end.0 - start.0) / 2.0, (end.1 - start.1) / 2.0);
    let chord = half.0.hypot(half.1);
    let radius = radius.max(chord);
    let away = (radius * radius - chord * chord).max(0.0).sqrt() / chord;
    let side = if is_long == is_clockwise { away } else { -away };
    let center = (start.0 + half.0 + side * half.1, start.1 + half.1 - side * half.0);
    let angle = |point: Point| (point.1 - center.1).atan2(point.0 - center.0);
    let (from, mut turn) = (angle(start), angle(end) - angle(start));
    if is_clockwise && turn < 0.0 {
        turn += 2.0 * PI;
    } else if !is_clockwise && turn > 0.0 {
        turn -= 2.0 * PI;
    }
    points.extend((1..LINES).map(|step| {
        let angle = from + turn * step as f64 / LINES as f64;
        (center.0 + radius * angle.cos(), center.1 + radius * angle.sin())
    }));
    points.push(end);
}

/// Add the cubic curve from the last point to `end`.
fn curve(points: &mut Vec<Point>, first: Point, second: Point, end: Point) {
    let Some(&start) = points.last() else { return };
    points.extend((1..=LINES).map(|step| {
        let after = step as f64 / LINES as f64;
        let before = 1.0 - after;
        let weights = [
            before.powi(3),
            3.0 * before * before * after,
            3.0 * before * after * after,
            after.powi(3),
        ];
        let of = |part: fn(Point) -> f64| {
            let parts = [start, first, second, end].map(part);
            parts.iter().zip(weights).map(|(part, weight)| part * weight).sum()
        };
        (of(|point| point.0), of(|point| point.1))
    }));
}

/// The points of the path `path`, which is one closed line.
pub fn of_path(path: &str) -> Result<Vec<Point>, String> {
    let mut words = Words { left: path };
    let (mut points, mut command): (Vec<Point>, _) = (Vec::new(), None);
    while let Some(letter) = words.command(command) {
        command = Some(letter);
        let last = points.last().copied().unwrap_or_default();
        match letter {
            'M' if points.is_empty() => points.push(words.point()?),
            'H' => points.push((words.number()?, last.1)),
            'V' => points.push((last.0, words.number()?)),
            'C' => curve(&mut points, words.point()?, words.point()?, words.point()?),
            'A' | 'a' => {
                let (radius, _, _) = (words.number()?, words.number()?, words.number()?);
                let flags = (words.number()? != 0.0, words.number()? != 0.0);
                let end = words.point()?;
                let from = if letter == 'a' { last } else { (0.0, 0.0) };
                arc(&mut points, radius, flags, (from.0 + end.0, from.1 + end.1));
            }
            'Z' if words.left.is_empty() => return Ok(points),
            other => return Err(format!("the command {other} is not known here")),
        }
    }
    Err("a path that is not closed".to_owned())
}

/// The points of a circle.
pub fn of_circle(center: Point, radius: f64) -> Vec<Point> {
    let left = (center.0 - radius, center.1);
    let right = (center.0 + radius, center.1);
    let mut points = vec![left];
    arc(&mut points, radius, (false, true), right);
    arc(&mut points, radius, (false, true), left);
    points
}

/// The points of a square with the side `side` and its corners cut round.
pub fn of_square(side: f64, corner: f64) -> Vec<Point> {
    let far = side - corner;
    let mut points = vec![(corner, 0.0), (far, 0.0)];
    for (end, next) in [
        ((side, corner), (side, far)),
        ((far, side), (corner, side)),
        ((0.0, far), (0.0, corner)),
        ((corner, 0.0), (corner, 0.0)),
    ] {
        arc(&mut points, corner, (false, true), end);
        points.push(next);
    }
    points
}
