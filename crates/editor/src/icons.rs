//! Small vector icons painted with egui shapes, so they stay crisp at any
//! zoom and need no icon font.
use crate::theme;
use egui::{Color32, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, Vec2, pos2, vec2};
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use view_model::WidgetKind;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Select,
    Hand,
    Text,
    Value,
    Arc,
    Bar,
    Rect,
    Circle,
    Undo,
    Redo,
    Plus,
    Duplicate,
    History,
    Close,
    Screen,
    Star,
    Menu,
    AlignLeft,
    AlignCenterX,
    AlignRight,
    AlignTop,
    AlignCenterY,
    AlignBottom,
    Forward,
    Backward,
}

impl Icon {
    pub fn widget(kind: WidgetKind) -> Self {
        match kind {
            WidgetKind::Label => Self::Text,
            WidgetKind::Value => Self::Value,
            WidgetKind::Arc => Self::Arc,
            WidgetKind::Bar => Self::Bar,
            WidgetKind::Rect => Self::Rect,
            WidgetKind::Circle => Self::Circle,
        }
    }
}

fn arc_points(c: Pos2, r: f32, from: f32, to: f32) -> Vec<Pos2> {
    let n = 20;
    (0..=n)
        .map(|i| c + Vec2::angled(from + (to - from) * i as f32 / n as f32) * r)
        .collect()
}

/// Paint `icon` centred in `rect` (designed on a 16 × 16 grid).
pub fn paint(p: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let s = rect.width().min(rect.height()) / 16.;
    let o = rect.center() - vec2(8., 8.) * s;
    let at = |x: f32, y: f32| o + vec2(x, y) * s;
    let st = Stroke::new(1.4 * s.max(0.8), color);
    let line = |pts: &[(f32, f32)]| {
        p.add(Shape::line(
            pts.iter().map(|&(x, y)| at(x, y)).collect(),
            st,
        ));
    };
    let r = |x0: f32, y0: f32, x1: f32, y1: f32| Rect::from_min_max(at(x0, y0), at(x1, y1));
    match icon {
        Icon::Select => {
            p.add(Shape::convex_polygon(
                [
                    (4., 2.5),
                    (12.5, 9.),
                    (8.6, 9.6),
                    (10.8, 13.8),
                    (9.2, 14.6),
                    (7., 10.4),
                    (4., 13.),
                ]
                .iter()
                .map(|&(x, y)| at(x, y))
                .collect(),
                Color32::TRANSPARENT,
                st,
            ));
        }
        Icon::Hand => {
            for (x, top) in [(5., 5.), (7.3, 3.), (9.6, 3.5), (11.9, 5.5)] {
                line(&[(x, 9.), (x, top)]);
            }
            p.add(Shape::line(arc_points(at(8.4, 9.5), 3.5 * s, 0., PI), st));
            line(&[(4.9, 9.5), (3.6, 8.)]);
        }
        Icon::Text => {
            line(&[(3.5, 4.), (12.5, 4.)]);
            line(&[(8., 4.), (8., 13.)]);
            line(&[(6.3, 13.), (9.7, 13.)]);
        }
        Icon::Value => {
            p.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "12",
                theme::bold(9.5 * s),
                color,
            );
            line(&[(3., 13.5), (13., 13.5)]);
        }
        Icon::Arc => {
            p.add(Shape::line(
                arc_points(at(8., 8.5), 5.5 * s, PI * 0.75, PI * 2.25),
                st,
            ));
            p.circle_filled(at(8., 8.5), 1.3 * s, color);
        }
        Icon::Bar => {
            p.rect_stroke(r(2., 6., 14., 10.), 2. * s, st, egui::StrokeKind::Middle);
            p.rect_filled(r(2.8, 6.8, 9., 9.2), 1. * s, color);
        }
        Icon::Rect => {
            p.rect_stroke(
                r(2.5, 3.5, 13.5, 12.5),
                1.5 * s,
                st,
                egui::StrokeKind::Middle,
            );
        }
        Icon::Circle => {
            p.circle_stroke(at(8., 8.), 5.5 * s, st);
        }
        Icon::Undo | Icon::Redo => {
            // Drawn as undo; redo is its mirror image.
            let fx = |x: f32| if icon == Icon::Redo { 16. - x } else { x };
            let pts: Vec<Pos2> = arc_points(pos2(8.5, 9.5), 4.5, -FRAC_PI_2, PI * 0.75)
                .into_iter()
                .map(|q| at(fx(q.x), q.y))
                .collect();
            p.add(Shape::line(pts, st));
            line(&[(fx(6.), 5.), (fx(8.5), 5.)]);
            line(&[(fx(8.2), 2.8), (fx(6.), 5.), (fx(8.2), 7.2)]);
        }
        Icon::Plus => {
            line(&[(8., 3.5), (8., 12.5)]);
            line(&[(3.5, 8.), (12.5, 8.)]);
        }
        Icon::History => {
            // Clock face with a counter-clockwise arrow tail.
            p.add(Shape::line(
                arc_points(at(8.5, 8.5), 5.5 * s, -PI * 0.9, PI * 0.85),
                st,
            ));
            line(&[(2.2, 4.8), (3.2, 7.6), (5.8, 6.4)]);
            line(&[(8.5, 5.2), (8.5, 8.8), (11., 10.3)]);
        }
        Icon::Close => {
            line(&[(4., 4.), (12., 12.)]);
            line(&[(12., 4.), (4., 12.)]);
        }
        Icon::Duplicate => {
            p.rect_stroke(r(5.5, 5.5, 13., 13.), 1.5 * s, st, egui::StrokeKind::Middle);
            line(&[(3., 10.5), (3., 3.), (10.5, 3.)]);
        }
        Icon::Screen => {
            p.rect_stroke(r(2.5, 3., 13.5, 13.), 1.5 * s, st, egui::StrokeKind::Middle);
            line(&[(2.5, 5.8), (13.5, 5.8)]);
        }
        Icon::Star => {
            let pts: Vec<Pos2> = (0..10)
                .map(|i| {
                    let a = -FRAC_PI_2 + i as f32 * TAU / 10.;
                    let rr = if i % 2 == 0 { 6. } else { 2.6 };
                    at(8., 8.5) + Vec2::angled(a) * rr * s
                })
                .collect();
            p.add(Shape::closed_line(pts.clone(), Stroke::new(1. * s, color)));
            // Fill as a fan of triangles: the star is not convex.
            for i in 0..10 {
                p.add(Shape::convex_polygon(
                    vec![at(8., 8.5), pts[i], pts[(i + 1) % 10]],
                    color,
                    Stroke::NONE,
                ));
            }
        }
        Icon::Menu => {
            for y in [4., 8., 12.] {
                p.circle_filled(at(8., y), 1.2 * s, color);
            }
        }
        Icon::AlignLeft => {
            line(&[(2.5, 2.), (2.5, 14.)]);
            p.rect_filled(r(4.5, 4., 13., 7.), 1. * s, color);
            p.rect_filled(r(4.5, 9., 10., 12.), 1. * s, color);
        }
        Icon::AlignCenterX => {
            line(&[(8., 2.), (8., 14.)]);
            p.rect_stroke(r(3., 4., 13., 7.), 1. * s, st, egui::StrokeKind::Middle);
            p.rect_stroke(r(5., 9., 11., 12.), 1. * s, st, egui::StrokeKind::Middle);
        }
        Icon::AlignRight => {
            line(&[(13.5, 2.), (13.5, 14.)]);
            p.rect_filled(r(3., 4., 11.5, 7.), 1. * s, color);
            p.rect_filled(r(6., 9., 11.5, 12.), 1. * s, color);
        }
        Icon::AlignTop => {
            line(&[(2., 2.5), (14., 2.5)]);
            p.rect_filled(r(4., 4.5, 7., 13.), 1. * s, color);
            p.rect_filled(r(9., 4.5, 12., 10.), 1. * s, color);
        }
        Icon::AlignCenterY => {
            line(&[(2., 8.), (14., 8.)]);
            p.rect_stroke(r(4., 3., 7., 13.), 1. * s, st, egui::StrokeKind::Middle);
            p.rect_stroke(r(9., 5., 12., 11.), 1. * s, st, egui::StrokeKind::Middle);
        }
        Icon::AlignBottom => {
            line(&[(2., 13.5), (14., 13.5)]);
            p.rect_filled(r(4., 3., 7., 11.5), 1. * s, color);
            p.rect_filled(r(9., 6., 12., 11.5), 1. * s, color);
        }
        Icon::Forward => {
            p.rect_stroke(r(2.5, 6., 9.5, 13.), 1. * s, st, egui::StrokeKind::Middle);
            p.rect_filled(r(6., 2.5, 13.5, 9.5), 1. * s, color);
        }
        Icon::Backward => {
            p.rect_filled(r(2.5, 6., 9.5, 13.), 1. * s, color);
            p.rect_stroke(r(6., 2.5, 13.5, 9.5), 1. * s, st, egui::StrokeKind::Middle);
        }
    }
}

/// Square icon button. `active` shows it as the current tool or toggle.
pub fn button(ui: &mut Ui, icon: Icon, active: bool, enabled: bool, tip: &str) -> Response {
    let size = Vec2::splat(28.);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    let p = ui.painter();
    let hovered = enabled && response.hovered();
    let (bg, fg) = if active {
        (theme::ACCENT.linear_multiply(0.18), theme::ACCENT)
    } else if hovered {
        (theme::CARD_HI, Color32::WHITE)
    } else if enabled {
        (Color32::TRANSPARENT, theme::TEXT_2)
    } else {
        (Color32::TRANSPARENT, theme::MUTED.linear_multiply(0.6))
    };
    p.rect_filled(rect, 6., bg);
    paint(p, rect.shrink(6.), icon, fg);
    let response = if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    };
    // Disabled buttons still explain themselves.
    response.on_hover_text(tip)
}
