//! The board's marks, drawn as bullpen web's page draws them (web/src/page/base.js's
//! MARKS): a task's by its status, a coordinator's by its word ("c-idle"), 16 points square.
//! A working or reviewed one's arc turns, once every 1.6 seconds.

use std::f32::consts::TAU;

use rune::shape::{LineCap, Shape};
use rune::{Beat, Color, Easing, El, Sequence, canvas};

use crate::theme::Pal;

const SIZE: f32 = 16.0;
const TURN: &[Beat] = &[
    Beat::new(0.0).rotate(0.0),
    Beat::new(1.6).rotate(TAU).easing(Easing::LINEAR),
];

pub fn mark(kind: &str, p: &Pal) -> El {
    mark_at(kind, p, SIZE)
}

pub fn mark_at(kind: &str, p: &Pal, size: f32) -> El {
    match kind {
        "review" => turning(p.blue_fill, p.blue, "M8 3a5 5 0 0 1 5 5", size),
        "working" | "c-working" => turning(p.track, p.ink2, "M8 3a5 5 0 0 1 4.3 2.5", size),
        _ => still(drawn(kind, p), size),
    }
}

fn drawn(kind: &str, p: &Pal) -> Shape {
    let shape = Shape::new();
    match kind {
        "needs" | "c-blocked" => shape.fill_svg(DISC, p.amber),
        "stopped" => shape.rounded_rect([3.0, 3.0, 10.0, 10.0], 2.5, p.red),
        "triage" => {
            shape
                .stroke_svg(&ring(5.2), 1.5, LineCap::Butt, p.ink2)
                .stroke_svg(&ring(2.2), 1.5, LineCap::Butt, p.ink2)
        }
        "ready" => shape.stroke_svg("M3.5 8.4l3 3 6-6.6", 2.2, LineCap::Round, p.green),
        "finished" => shape.fill_svg("M8 2.5l5.5 5.5L8 13.5 2.5 8z", p.green),
        "todo" | "c-unknown" => dotted(shape, p.ink3),
        "dropped" => shape.stroke_svg("M4.5 8h7", 1.8, LineCap::Round, p.ink3),
        "c-idle" => shape.stroke_svg(&ring(5.0), 1.6, LineCap::Butt, p.ink3),
        "c-gone" => shape.stroke_svg("M4.5 4.5l7 7M11.5 4.5l-7 7", 2.0, LineCap::Round, p.amber),
        _ => shape.fill_svg(&disc(2.2), p.ink3),
    }
}

const DISC: &str = "M3 8a5 5 0 1 0 10 0a5 5 0 1 0-10 0z";

fn disc(r: f32) -> String {
    format!("{}z", ring(r))
}

fn ring(r: f32) -> String {
    format!(
        "M{} 8a{r} {r} 0 1 0 {} 0a{r} {r} 0 1 0 {} 0",
        8.0 - r,
        2.0 * r,
        -2.0 * r
    )
}

fn dotted(mut shape: Shape, color: Color) -> Shape {
    let (r, dash, gap) = (5.0f32, 1.6f32, 2.3f32);
    let mut at = 0.0;
    while at < TAU * r {
        let (a, b) = (at / r - TAU / 4.0, ((at + dash).min(TAU * r)) / r - TAU / 4.0);
        let points: Vec<[f32; 2]> = (0..=4)
            .map(|i| a + (b - a) * i as f32 / 4.0)
            .map(|t| [8.0 + r * t.cos(), 8.0 + r * t.sin()])
            .collect();
        shape = shape.stroke(points, 1.6, color);
        at += dash + gap;
    }
    shape
}

fn still(shape: Shape, size: f32) -> El {
    canvas(shape.view_box(SIZE, SIZE)).size(size, size)
}

fn turning(track: Color, arc: Color, d: &str, size: f32) -> El {
    let ring = Shape::new().stroke_svg(&ring(5.0), 2.0, LineCap::Butt, track);
    let arc = Shape::new().stroke_svg(d, 2.0, LineCap::Round, arc);
    still(ring, size).child(still(arc, size).sequence(Sequence::new(TURN).repeating()))
}
