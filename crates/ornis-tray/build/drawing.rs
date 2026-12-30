//! The shapes of an official drawing, and their pixels.

use crate::outline::{Point, of_circle, of_path, of_square};

/// How many looks each pixel has in each direction.
const LOOKS: usize = 8;

/// A shape of one color.
pub struct Shape {
    points: Vec<Point>,
    color: [u8; 3],
}

/// The value of the attribute `name` of `tag`.
fn attribute<'tag>(tag: &'tag str, name: &str) -> Result<&'tag str, String> {
    let begin = format!(" {name}=\"");
    let value = tag.split_once(&begin).and_then(|(_, rest)| rest.split_once('"'));
    value
        .map(|(value, _)| value)
        .ok_or_else(|| format!("no {name} in {tag}"))
}

fn number(tag: &str, name: &str) -> Result<f64, String> {
    let value = attribute(tag, name)?;
    value.parse().map_err(|_| format!("not a number: {value}"))
}

/// The color `#RRGGBB` of `tag`.
fn color(tag: &str) -> Result<[u8; 3], String> {
    let digits = attribute(tag, "fill")?
        .strip_prefix('#')
        .filter(|digits| digits.len() == 6);
    let number = digits.and_then(|digits| u32::from_str_radix(digits, 16).ok());
    let [_, red, green, blue] = number.ok_or_else(|| format!("no color in {tag}"))?.to_be_bytes();
    Ok([red, green, blue])
}

/// The move and the scale of a group, `translate(x y) scale(s)`.
fn moved(tag: &str) -> Result<(Point, f64), String> {
    let value = attribute(tag, "transform")?;
    let numbers: Vec<f64> = value
        .split(|letter: char| !letter.is_ascii_digit() && letter != '.')
        .filter_map(|word| word.parse().ok())
        .collect();
    match numbers.as_slice() {
        [x, y, scale] if value.starts_with("translate(") => Ok(((*x, *y), *scale)),
        _ => Err(format!("a group that is not known here: {value}")),
    }
}

/// The shapes of `drawing`, in their order, in a square whose side is 1. Anything that is not known is an error: the build
/// stops, and nothing is drawn in another way.
pub fn shapes(drawing: &str) -> Result<Vec<Shape>, String> {
    let (mut shapes, mut side, mut place) = (Vec::new(), None, ((0.0, 0.0), 1.0));
    for tag in drawing.split('<').skip(1) {
        let name = tag.split([' ', '>', '/']).next().unwrap_or_default();
        let points = match name {
            "svg" => {
                let view = attribute(tag, "viewBox")?;
                let known = view.strip_prefix("0 0 ").and_then(|sides| sides.split_once(' '));
                side = known
                    .filter(|(width, height)| width == height)
                    .and_then(|(width, _)| width.parse().ok());
                continue;
            }
            "g" => {
                place = moved(tag)?;
                continue;
            }
            "" | "title" => continue,
            "rect" => of_square(number(tag, "width")?, number(tag, "rx")?),
            "path" => of_path(attribute(tag, "d")?)?,
            "circle" => of_circle((number(tag, "cx")?, number(tag, "cy")?), number(tag, "r")?),
            other => return Err(format!("the element {other} is not known here")),
        };
        let side: f64 = side.ok_or("a drawing that is no square")?;
        let ((x, y), scale) = place;
        shapes.push(Shape {
            points: points
                .into_iter()
                .map(|point| ((x + scale * point.0) / side, (y + scale * point.1) / side))
                .collect(),
            color: color(tag)?,
        });
    }
    Ok(shapes)
}

/// Where the line `y` crosses the outline, in order: the shape is between the first and the second, and so on.
fn crossings(points: &[Point], y: f64) -> Vec<f64> {
    let next = points.iter().cycle().skip(1);
    let crossed = points
        .iter()
        .zip(next)
        .filter(|(from, to)| (from.1 <= y) != (to.1 <= y));
    let mut found: Vec<f64> = crossed
        .map(|(from, to)| from.0 + (y - from.1) / (to.1 - from.1) * (to.0 - from.0))
        .collect();
    found.sort_by(f64::total_cmp);
    found
}

/// How much of each pixel of an image with the side `side` the shape covers, from 0 to 1.
fn covered(shape: &Shape, side: usize) -> Vec<f64> {
    let lines = side * LOOKS;
    let mut looks = vec![0_u32; side * side];
    for line in 0..lines {
        let crossings = crossings(&shape.points, (line as f64 + 0.5) / lines as f64);
        for column in 0..lines {
            let x = (column as f64 + 0.5) / lines as f64;
            if crossings.iter().filter(|crossing| **crossing <= x).count() % 2 == 1 {
                looks[line / LOOKS * side + column / LOOKS] += 1;
            }
        }
    }
    let all = (LOOKS * LOOKS) as f64;
    looks.into_iter().map(|looks| f64::from(looks) / all).collect()
}

/// The pixels of `shapes`, each over the ones before, as red, green, blue and how opaque it is.
pub fn pixels(shapes: &[Shape], side: usize) -> Vec<u8> {
    let mut image = vec![[0.0_f64; 4]; side * side];
    for shape in shapes {
        for (pixel, covered) in image.iter_mut().zip(covered(shape, side)) {
            let opaque = covered + pixel[3] * (1.0 - covered);
            if opaque > 0.0 {
                for (part, color) in pixel.iter_mut().zip(shape.color) {
                    *part = (f64::from(color) * covered + *part * pixel_weight(opaque, covered)) / opaque;
                }
            }
            pixel[3] = opaque;
        }
    }
    let byte = |value: f64| value.round().clamp(0.0, 255.0) as u8;
    let bytes = image
        .into_iter()
        .map(|[red, green, blue, opaque]| [byte(red), byte(green), byte(blue), byte(opaque * 255.0)]);
    bytes.flatten().collect()
}

/// How much what was there before is left under a shape that covers `covered`, when both together are `opaque`.
fn pixel_weight(opaque: f64, covered: f64) -> f64 {
    opaque - covered
}
