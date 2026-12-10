//! The ceiba of the entry screens: a grille of dots that grow under the
//! pointer and leave a short trail where it passed (DESIGN.md, «Sign-in
//! illustration»). Only the dots of the tree react, and the style sheet
//! does the motion, so `prefers-reduced-motion` leaves the drawing still.

use std::time::Duration;

use leptos::prelude::*;
use leptos::{ev, html};
use wasm_bindgen::JsCast;

use super::store;

const DRAWING: &str = include_str!("../../assets/ceiba.svg");
/// The drawing's `viewBox`.
const WIDTH: f64 = 720.0;
const HEIGHT: f64 = 900.0;
/// How far from the path of the pointer a dot belongs to the trail, or only
/// swells next to it, in units of the drawing (its dots are 13 apart).
const TRAIL: f64 = 9.0;
const HALO: f64 = 30.0;
/// How long a dot stays grown before it shrinks back.
const TRAIL_STAYS: Duration = Duration::from_millis(450);
const HALO_STAYS: Duration = Duration::from_millis(90);

type Point = (f64, f64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Glow {
    Off,
    Halo,
    Trail,
}

impl Glow {
    fn class(self) -> &'static str {
        match self {
            Self::Off => "",
            Self::Halo => "halo",
            Self::Trail => "trail",
        }
    }
}

struct Dot {
    element: web_sys::Element,
    at: Point,
    glow: Glow,
    /// Counts the times it was lit: only the last one turns it off.
    lit: u32,
}

/// A point of the box the drawing fills, in units of the drawing, which
/// covers the box centered and resting on its bottom edge (`xMidYMax slice`).
fn in_drawing(point: Point, size: Point) -> Point {
    let scale = (size.0 / WIDTH).max(size.1 / HEIGHT);
    (
        (point.0 - (size.0 - WIDTH * scale) / 2.0) / scale,
        (point.1 - (size.1 - HEIGHT * scale)) / scale,
    )
}

/// The distance from a point to the stretch the pointer covered: a fast
/// pointer skips many dots between two events.
fn distance(point: Point, from: Point, to: Point) -> f64 {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let length = dx * dx + dy * dy;
    let along = if length == 0.0 {
        0.0
    } else {
        (((point.0 - from.0) * dx + (point.1 - from.1) * dy) / length).clamp(0.0, 1.0)
    };
    (point.0 - from.0 - along * dx).hypot(point.1 - from.1 - along * dy)
}

fn glow(dot: Point, from: Point, to: Point) -> Glow {
    let distance = distance(dot, from, to);
    if distance <= TRAIL {
        Glow::Trail
    } else if distance <= HALO {
        Glow::Halo
    } else {
        Glow::Off
    }
}

/// The dots of the tree, without the ground, the background or the sun.
fn tree(drawing: &web_sys::Element) -> Vec<Dot> {
    let Ok(circles) = drawing.query_selector_all(".tree circle") else {
        return Vec::new();
    };
    let number = |element: &web_sys::Element, name| element.get_attribute(name)?.parse().ok();
    (0..circles.length())
        .filter_map(|index| {
            let element: web_sys::Element = circles.get(index)?.dyn_into().ok()?;
            let at = (number(&element, "cx")?, number(&element, "cy")?);
            Some(Dot {
                element,
                at,
                glow: Glow::Off,
                lit: 0,
            })
        })
        .collect()
}

#[component]
pub fn Ceiba() -> impl IntoView {
    let store = store();
    let drawing = NodeRef::<html::Div>::new();
    let dots = StoredValue::new_local(Vec::<Dot>::new());
    let last = StoredValue::new(None::<Point>);

    let turn_off = move |lit: Vec<(usize, u32)>| {
        // The screen may be gone by the time the trail fades.
        let _ = dots.try_update_value(|dots| {
            for (index, times) in lit {
                if let Some(dot) = dots.get_mut(index)
                    && dot.lit == times
                {
                    dot.glow = Glow::Off;
                    let _ = dot.element.set_attribute("class", Glow::Off.class());
                }
            }
        });
    };
    let moved = move |ev: ev::PointerEvent| {
        let Some(drawing) = drawing.get_untracked() else {
            return;
        };
        let area = drawing.get_bounding_client_rect();
        let to = in_drawing(
            (
                f64::from(ev.client_x()) - area.left(),
                f64::from(ev.client_y()) - area.top(),
            ),
            (area.width(), area.height()),
        );
        let from = last.get_value().unwrap_or(to);
        last.set_value(Some(to));
        let (mut trail, mut halo) = (Vec::new(), Vec::new());
        dots.update_value(|dots| {
            if dots.is_empty() {
                *dots = tree(&drawing);
            }
            for (index, dot) in dots.iter_mut().enumerate() {
                let glow = glow(dot.at, from, to);
                // The halo of the next step does not erase the trail.
                if glow == Glow::Off || glow < dot.glow {
                    continue;
                }
                if glow != dot.glow {
                    dot.glow = glow;
                    let _ = dot.element.set_attribute("class", glow.class());
                }
                dot.lit = dot.lit.wrapping_add(1);
                match glow {
                    Glow::Trail => trail.push((index, dot.lit)),
                    _ => halo.push((index, dot.lit)),
                }
            }
        });
        for (lit, stays) in [(trail, TRAIL_STAYS), (halo, HALO_STAYS)] {
            if !lit.is_empty() {
                set_timeout(move || turn_off(lit), stays);
            }
        }
    };

    view! {
        <div
            class="grille"
            role="img"
            aria-label=move || store.texts().ceiba_alt
            node_ref=drawing
            inner_html=DRAWING
            on:pointermove=moved
            on:pointerleave=move |_| last.set_value(None)
        ></div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_drawing_covers_its_box_from_the_bottom_center() {
        assert_eq!(in_drawing((360.0, 450.0), (720.0, 900.0)), (360.0, 450.0));
        // A wider box cuts the top of the drawing.
        assert_eq!(in_drawing((0.0, 900.0), (1440.0, 900.0)), (0.0, 900.0));
        assert_eq!(in_drawing((0.0, 0.0), (1440.0, 900.0)), (0.0, 450.0));
        // A narrower one cuts both sides.
        assert_eq!(in_drawing((0.0, 0.0), (360.0, 900.0)), (180.0, 0.0));
    }

    #[test]
    fn a_fast_pointer_lights_the_dots_it_jumped_over() {
        let (from, to) = ((0.0, 0.0), (200.0, 0.0));
        assert_eq!(glow((100.0, 5.0), from, to), Glow::Trail);
        assert_eq!(glow((100.0, 20.0), from, to), Glow::Halo);
        assert_eq!(glow((100.0, 40.0), from, to), Glow::Off);
        assert_eq!(glow((240.0, 0.0), from, to), Glow::Off);
    }

    #[test]
    fn a_still_pointer_lights_only_what_is_around_it() {
        let at = (50.0, 50.0);
        assert_eq!(glow((52.0, 50.0), at, at), Glow::Trail);
        assert_eq!(glow((90.0, 50.0), at, at), Glow::Off);
    }

    #[test]
    fn the_drawing_marks_the_dots_of_the_tree() {
        assert!(DRAWING.contains(r#"viewBox="0 0 720 900""#));
        assert!(DRAWING.contains(r#"preserveAspectRatio="xMidYMax slice""#));
        assert!(DRAWING.contains(r#"<g class="tree""#));
    }
}
