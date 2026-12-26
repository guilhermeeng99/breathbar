//! SPEC-0033 AC-2 and AC-3.

use super::*;

const SCALES: [f64; 7] = [1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 2.25];

fn rect(x: f64, y: f64, w: f64, h: f64) -> PxRect {
    PxRect { x, y, w, h }
}

/// A monitor at `(x, y)` with a bar of `bar` logical pixels on `edge`.
fn area(x: f64, y: f64, w: f64, h: f64, scale: f64, edge: Edge, bar: f64) -> Area {
    let b = bar * scale;
    let work = match edge {
        Edge::Top => rect(x, y + b, w, h - b),
        Edge::Bottom => rect(x, y, w, h - b),
        Edge::Left => rect(x + b, y, w - b, h),
        Edge::Right => rect(x, y, w - b, h),
    };
    Area {
        monitor: rect(x, y, w, h),
        work,
        scale,
    }
}

/// An icon in the middle of the bar's thickness, near its far end.
fn icon_on(a: &Area, edge: Edge) -> PxRect {
    let s = 24.0 * a.scale;
    let m = &a.monitor;
    match edge {
        Edge::Top => rect(m.right() - 300.0 * a.scale, m.y + 4.0, s, s),
        Edge::Bottom => rect(m.right() - 300.0 * a.scale, m.bottom() - 4.0 - s, s, s),
        Edge::Left => rect(m.x + 4.0, m.bottom() - 150.0 * a.scale, s, s),
        Edge::Right => rect(m.right() - 4.0 - s, m.bottom() - 150.0 * a.scale, s, s),
    }
}

/// The side of the frame that touches the bar.
fn bar_side(edge: Edge, f: Frame) -> i32 {
    match edge {
        Edge::Top => f.y,
        Edge::Bottom => f.y + f.h,
        Edge::Left => f.x,
        Edge::Right => f.x + f.w,
    }
}

fn inside(f: Frame, r: &PxRect) -> bool {
    f64::from(f.x) >= r.x
        && f64::from(f.y) >= r.y
        && f64::from(f.x + f.w) <= r.right()
        && f64::from(f.y + f.h) <= r.bottom()
}

fn heights() -> impl Iterator<Item = f64> {
    (0..=60).map(|i| f64::from(i) * 20.0 + 0.3)
}

#[test]
fn each_edge_is_kept() {
    for scale in SCALES {
        for edge in EDGES {
            let (w, h) = (1920.0 * scale, 1080.0 * scale);
            let a = area(0.0, 0.0, w, h, scale, edge, 48.0);
            let icon = icon_on(&a, edge);
            let p = place(Some(icon), &[a], 0).unwrap();
            assert_eq!((p.edge, p.anchor), (edge, Some(icon)), "{edge:?} {scale}");
            let at = match edge {
                Edge::Top => a.work.y,
                Edge::Bottom => a.work.bottom(),
                Edge::Left => a.work.x,
                Edge::Right => a.work.right(),
            };
            for card in heights() {
                let f = frame(&p, card);
                assert!(inside(f, &a.work), "{edge:?} {scale} {card}: {f:?}");
                let off = f64::from(bar_side(edge, f)) - at;
                assert!(off.abs() <= 0.5, "{edge:?} {scale} {card}: {f:?}");
            }
        }
    }
}

#[test]
fn the_panel_is_centred_on_the_icon_and_lines_up_beside_a_vertical_bar() {
    let a = area(0.0, 0.0, 1920.0, 1080.0, 1.0, Edge::Bottom, 48.0);
    let p = place(Some(rect(1400.0, 1044.0, 24.0, 24.0)), &[a], 0).unwrap();
    let f = frame(&p, 300.0);
    assert_eq!(f.x, 1412 - 392 / 2);
    assert_eq!((f.y, f.h), (1032 - 324, 324));

    let a = area(0.0, 0.0, 1920.0, 1080.0, 1.0, Edge::Right, 60.0);
    let p = place(Some(rect(1878.0, 700.0, 24.0, 24.0)), &[a], 0).unwrap();
    let f = frame(&p, 300.0);
    assert_eq!(f.x + f.w, 1860);
    let card_bottom = f.y + f.h - 16;
    assert_eq!(card_bottom, 724, "the lower edges of card and icon");
    // It grows upwards, away from that edge.
    let taller = frame(&p, 400.0);
    assert_eq!(taller.y + taller.h, f.y + f.h);
}

#[test]
fn a_hidden_bar_uses_the_icon() {
    let screen = rect(0.0, 0.0, 1920.0, 1080.0);
    let a = Area {
        monitor: screen,
        work: screen,
        scale: 1.0,
    };
    for (icon, edge, side) in [
        (rect(1500.0, 1040.0, 24.0, 30.0), Edge::Bottom, 1040),
        (rect(1500.0, 10.0, 24.0, 30.0), Edge::Top, 40),
        (rect(10.0, 700.0, 24.0, 24.0), Edge::Left, 34),
        (rect(1880.0, 700.0, 24.0, 24.0), Edge::Right, 1880),
    ] {
        let p = place(Some(icon), &[a], 0).unwrap();
        assert_eq!(p.edge, edge);
        for card in heights() {
            let f = frame(&p, card);
            assert_eq!(bar_side(edge, f), side, "{edge:?} {card}");
            assert!(inside(f, &screen), "{edge:?} {card}: {f:?}");
        }
    }
}

#[test]
fn a_second_monitor_with_another_scale() {
    let first = area(0.0, 0.0, 1920.0, 1080.0, 1.0, Edge::Bottom, 48.0);
    // To the left and higher, at 150 %: negative coordinates.
    let second = area(-2880.0, -300.0, 2880.0, 1800.0, 1.5, Edge::Bottom, 48.0);
    let areas = [first, second];
    let icon = icon_on(&second, Edge::Bottom);
    let p = place(Some(icon), &areas, 0).unwrap();
    assert_eq!(p.area, second);
    for card in heights() {
        let f = frame(&p, card);
        assert_eq!(f.w, 588, "392 at 150 %");
        assert_eq!(f.y + f.h, 1500 - 72);
        assert!(inside(f, &second.work), "{f:?}");
    }
}

#[test]
fn heights_are_rounded_up() {
    for scale in SCALES {
        let a = area(
            0.0,
            0.0,
            4000.0 * scale,
            2000.0 * scale,
            scale,
            Edge::Bottom,
            48.0,
        );
        let p = place(None, &[a], 0).unwrap();
        let most = a.work.h * 0.8;
        for card in heights() {
            let h = f64::from(frame(&p, card).h);
            let asked = (8.0 + card + 16.0) * scale;
            assert!(
                h >= asked.min(most.floor()),
                "{scale} {card}: {h} < {asked}"
            );
            assert!(h <= most, "{scale} {card}: {h} > {most}");
            assert!(h >= 144.0 * scale, "{scale} {card}: {h}");
            // Never more than the page needs, except at the minimum.
            assert!(h < asked.max(144.0 * scale) + 1.001, "{scale} {card}: {h}");
        }
    }
}

#[test]
fn no_anchor_uses_the_corner() {
    let main = area(1920.0, 0.0, 1920.0, 1080.0, 1.0, Edge::Bottom, 48.0);
    let other = area(0.0, 0.0, 1920.0, 1080.0, 1.0, Edge::Bottom, 48.0);
    let areas = [other, main];
    for anchor in [
        None,
        Some(rect(100.0, 1040.0, 0.0, 0.0)),
        Some(rect(100.0, 1040.0, 24.0, 0.0)),
        Some(rect(-5000.0, 1040.0, 24.0, 24.0)),
        Some(rect(f64::NAN, 1040.0, 24.0, 24.0)),
    ] {
        let p = place(anchor, &areas, 1).unwrap();
        assert_eq!((p.area, p.edge, p.anchor), (main, Edge::Bottom, None));
        let f = frame(&p, 300.0);
        assert_eq!((f.x + f.w, f.y + f.h), (3840, 1032));
    }
    for (edge, corner) in [
        (Edge::Top, (1920, 48)),
        (Edge::Left, (440, 1080)),
        (Edge::Right, (1872, 1080)),
    ] {
        let a = area(0.0, 0.0, 1920.0, 1080.0, 1.0, edge, 48.0);
        let f = frame(&place(None, &[a], 0).unwrap(), 300.0);
        let y = if edge == Edge::Top { f.y } else { f.y + f.h };
        assert_eq!((f.x + f.w, y), corner, "{edge:?}");
    }
    assert_eq!(place(None, &[], 0), None);
    assert_eq!(place(Some(rect(1.0, 1.0, 9.0, 9.0)), &[], 0), None);
    // The main monitor went away between the two questions.
    assert_eq!(place(None, &[other], 7).unwrap().area, other);
}

#[test]
fn a_dock_does_not_win_over_the_top_bar() {
    // Ubuntu: a bar of 32 at the top and a dock of 70 at the left.
    let a = Area {
        monitor: rect(0.0, 0.0, 1920.0, 1080.0),
        work: rect(70.0, 32.0, 1850.0, 1048.0),
        scale: 1.0,
    };
    let p = place(None, &[a], 0).unwrap();
    assert_eq!(p.edge, Edge::Top);
    let f = frame(&p, 300.0);
    assert_eq!((f.x + f.w, f.y), (1920, 32));
    let icon = place(Some(rect(1700.0, 4.0, 24.0, 24.0)), &[a], 0).unwrap();
    assert_eq!(icon.edge, Edge::Top);
}

#[test]
fn a_far_pointer_is_no_anchor() {
    let a = area(0.0, 0.0, 1920.0, 1080.0, 1.0, Edge::Top, 32.0);
    let second = area(1920.0, 0.0, 3840.0, 2160.0, 2.0, Edge::Bottom, 48.0);
    let areas = [a, second];
    let pointer = |x, y| pointer_anchor((x, y), &areas);
    assert_eq!(pointer(1500.0, 12.0), Some(rect(1500.0, 12.0, 1.0, 1.0)));
    assert!(pointer(1500.0, 96.0).is_some());
    assert_eq!(pointer(1500.0, 97.0), None, "far from the bar");
    assert_eq!(pointer(0.0, 0.0), None, "what Wayland reports");
    assert_eq!(pointer(-10.0, 12.0), None, "off the monitors");
    assert_eq!(pointer(f64::NAN, 12.0), None);
    // 96 logical pixels are 192 physical ones at 200 %.
    assert!(pointer(3000.0, 2160.0 - 192.0).is_some());
    assert_eq!(pointer(3000.0, 2160.0 - 193.0), None);
}

#[test]
fn a_window_without_a_tray_has_no_margins_and_is_centred() {
    let a = area(0.0, 0.0, 3840.0, 2160.0, 2.0, Edge::Top, 32.0);
    let size = |card| {
        let f = window_frame(&a, card);
        (f.w, f.h)
    };
    assert_eq!(size(300.0), (784, 600));
    assert_eq!(size(10.0), (784, 288));
    assert_eq!(size(5000.0), (784, (2096.0_f64 * 0.8) as i32));
    let f = window_frame(&a, 300.0);
    assert_eq!((f.x, f.y), (1920 - 392, 64 + (2096 - 600) / 2));
    assert!(inside(f, &a.work));
}

/// GTK gets pixels of the page. tao would turn physical ones into those with
/// the scale of the window, which can be another one than the monitor's.
#[test]
fn gtk_gets_the_same_width_at_every_scale() {
    for scale in [1.0, 2.0, 3.0] {
        let screen = |edge| area(0.0, 0.0, 1920.0 * scale, 1080.0 * scale, scale, edge, 32.0);
        for card in heights() {
            let window = window_frame(&screen(Edge::Top), card).in_points(scale);
            assert_eq!(window.w, WINDOW_W as i32, "{scale}");
            let limit = (1048.0 * MAX_SHARE).floor() as i32;
            let enough = f64::from(window.h) >= card.max(MIN_CARD_H);
            assert!(enough || window.h >= limit, "{scale} {card} {window:?}");

            for (edge, side) in [(Edge::Top, 32), (Edge::Bottom, 1048)] {
                let place = place(None, &[screen(edge)], 0).unwrap();
                let panel = frame(&place, card).in_points(scale);
                assert_eq!(panel.w, WINDOW_W as i32, "{scale}");
                assert_eq!(bar_side(edge, panel), side, "{scale} {card} {panel:?}");
            }
        }
    }
    let odd = Frame {
        x: 1,
        y: 1199,
        w: 785,
        h: 801,
    };
    let points = Frame {
        x: 0,
        y: 599,
        w: 393,
        h: 401,
    };
    assert_eq!(odd.in_points(2.0), points);
}

#[test]
fn a_work_area_smaller_than_the_panel_keeps_the_corner_on_screen() {
    let a = area(0.0, 0.0, 300.0, 200.0, 1.0, Edge::Bottom, 40.0);
    let f = frame(&place(None, &[a], 0).unwrap(), 300.0);
    assert_eq!((f.x, f.h), (0, 128));
    assert_eq!(f.y + f.h, 160);
}
