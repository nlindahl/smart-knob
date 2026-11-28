//! Design canvas: a zoomable, pannable workspace with rulers, the display
//! frame, selection handles, smart guides and click-to-place tools.
use super::{Editor, Gesture, Tool, clamp_widget, default_widget, layers::widget_name};
use crate::theme;
use egui::{
    Align2, Color32, CursorIcon, FontId, Painter, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2,
    pos2, vec2,
};
use view_model::{MAX_WIDGETS, Widget, WidgetKind};

pub const MIN_ZOOM: f32 = 0.5;
pub const MAX_ZOOM: f32 = 12.;
const RULER: f32 = 22.;
/// Snap distance in screen points.
const SNAP: f32 = 6.;

/// Resize handle on the selection box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handle {
    N,
    S,
    E,
    W,
    NE,
    NW,
    SE,
    SW,
}
impl Handle {
    const ALL: [Self; 8] = [
        Self::NW,
        Self::N,
        Self::NE,
        Self::E,
        Self::SE,
        Self::S,
        Self::SW,
        Self::W,
    ];
    /// Position on a rect, as fractions of its size.
    fn anchor(self) -> Vec2 {
        match self {
            Self::NW => vec2(0., 0.),
            Self::N => vec2(0.5, 0.),
            Self::NE => vec2(1., 0.),
            Self::E => vec2(1., 0.5),
            Self::SE => vec2(1., 1.),
            Self::S => vec2(0.5, 1.),
            Self::SW => vec2(0., 1.),
            Self::W => vec2(0., 0.5),
        }
    }
    fn cursor(self) -> CursorIcon {
        match self {
            Self::N | Self::S => CursorIcon::ResizeVertical,
            Self::E | Self::W => CursorIcon::ResizeHorizontal,
            Self::NW | Self::SE => CursorIcon::ResizeNwSe,
            Self::NE | Self::SW => CursorIcon::ResizeNeSw,
        }
    }
    /// Which edges move: (left, top, right, bottom).
    fn edges(self) -> (bool, bool, bool, bool) {
        let a = self.anchor();
        (a.x == 0., a.y == 0., a.x == 1., a.y == 1.)
    }
}

/// Snap one axis: shift `edges` (positions of the moving edges) by the
/// smallest offset that lands one of them on a target within `tol`.
/// Returns the offset and the target it snapped to.
fn snap(edges: &[f32], targets: &[f32], tol: f32) -> (f32, Option<f32>) {
    let mut best: Option<(f32, f32)> = None;
    for &e in edges {
        for &t in targets {
            let d = t - e;
            if d.abs() <= tol && best.is_none_or(|(b, _)| d.abs() < b.abs()) {
                best = Some((d, t));
            }
        }
    }
    best.map_or((0., None), |(d, t)| (d, Some(t)))
}

/// Snap targets along x (vertical guides) and y from the display and the
/// other widgets: their edges and centres.
fn targets(widgets: &[Widget], skip: usize) -> (Vec<f32>, Vec<f32>) {
    let mut xs = vec![0., 120., 240.];
    let mut ys = vec![0., 120., 240.];
    for (i, w) in widgets.iter().enumerate() {
        if i == skip {
            continue;
        }
        let (x, y, ww, wh) = (w.x as f32, w.y as f32, w.w as f32, w.h as f32);
        xs.extend([x, x + ww / 2., x + ww]);
        ys.extend([y, y + wh / 2., y + wh]);
    }
    (xs, ys)
}

/// Widget moved by `d` display pixels, snapped to `targets`.
pub(super) fn moved(
    o: &Widget,
    d: Vec2,
    widgets: &[Widget],
    skip: usize,
    tol: f32,
) -> (Widget, Vec<(bool, f32)>) {
    let (xs, ys) = targets(widgets, skip);
    let (x, y, w, h) = (o.x as f32 + d.x, o.y as f32 + d.y, o.w as f32, o.h as f32);
    let (dx, gx) = snap(&[x, x + w / 2., x + w], &xs, tol);
    let (dy, gy) = snap(&[y, y + h / 2., y + h], &ys, tol);
    let mut n = o.clone();
    n.x = (x + dx).round().clamp(0., 240. - w) as i16;
    n.y = (y + dy).round().clamp(0., 240. - h) as i16;
    let guides = gx
        .map(|g| (true, g))
        .into_iter()
        .chain(gy.map(|g| (false, g)))
        .collect();
    (n, guides)
}

/// Widget resized by dragging `handle` by `d` display pixels.
pub(super) fn resized(
    o: &Widget,
    handle: Handle,
    d: Vec2,
    widgets: &[Widget],
    skip: usize,
    tol: f32,
) -> (Widget, Vec<(bool, f32)>) {
    let (xs, ys) = targets(widgets, skip);
    let (ml, mt, mr, mb) = handle.edges();
    let (mut l, mut t) = (o.x as f32, o.y as f32);
    let (mut r, mut b) = (l + o.w as f32, t + o.h as f32);
    let mut guides = vec![];
    if ml || mr {
        let e = if ml { l + d.x } else { r + d.x };
        let (s, g) = snap(&[e], &xs, tol);
        let e = (e + s).round().clamp(0., 240.);
        if ml {
            l = e.min(r - 1.);
        } else {
            r = e.max(l + 1.);
        }
        guides.extend(g.map(|g| (true, g)));
    }
    if mt || mb {
        let e = if mt { t + d.y } else { b + d.y };
        let (s, g) = snap(&[e], &ys, tol);
        let e = (e + s).round().clamp(0., 240.);
        if mt {
            t = e.min(b - 1.);
        } else {
            b = e.max(t + 1.);
        }
        guides.extend(g.map(|g| (false, g)));
    }
    let mut n = o.clone();
    if o.kind == WidgetKind::Circle {
        // Keep circles round, anchored at the opposite side or corner.
        let side = match (ml || mr, mt || mb) {
            (true, true) => (r - l).max(b - t),
            (true, false) => r - l,
            _ => b - t,
        };
        let side = side.round().clamp(1., 240.);
        if ml {
            l = r - side;
        } else if !mr {
            l = (l + r - side) / 2.;
        }
        if mt {
            t = b - side;
        } else if !mb {
            t = (t + b - side) / 2.;
        }
        (r, b) = (l + side, t + side);
        guides.clear();
    }
    n.x = l.round() as i16;
    n.y = t.round() as i16;
    n.w = (r - l).round().max(1.) as u16;
    n.h = (b - t).round().max(1.) as u16;
    clamp_widget(&mut n);
    (n, guides)
}

/// A "nice" ruler step, in display pixels, for a zoom level.
fn ruler_step(zoom: f32) -> f32 {
    [5., 10., 20., 25., 50., 100., 200.]
        .into_iter()
        .find(|s| s * zoom >= 46.)
        .unwrap_or(200.)
}

impl Editor {
    pub(super) fn canvas(&mut self, root: &mut egui::Ui, ms: u32) {
        let ctx = root.ctx().clone();
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(theme::BG))
            .show(root, |ui| {
                let full = ui.max_rect();
                let area = Rect::from_min_max(full.min + vec2(RULER, RULER), full.max);
                if self.zoom <= 0. {
                    let fit = ((area.width() - 120.).min(area.height() - 150.) / 240.)
                        .clamp(MIN_ZOOM, MAX_ZOOM);
                    self.zoom = (fit * 4.).floor() / 4.;
                    self.pan = vec2(0., 8.);
                }
                self.update_preview(&ctx, ms, self.zoom < 2.);
                let response = ui.interact(area, ui.id().with("canvas"), Sense::click_and_drag());
                self.canvas_input(&ctx, area, &response);
                let z = self.zoom;
                let screen =
                    Rect::from_center_size(area.center() + self.pan, Vec2::splat(240. * z));
                let p = ui.painter_at(area);
                self.paint_workspace(&p, area, screen);
                let pointer = ctx.pointer_hover_pos().filter(|p| area.contains(*p));
                self.paint_overlays(&p, screen, pointer, &response);
                self.paint_rulers(&ui.painter_at(full), full, screen);
                self.paint_footer(&ui.painter_at(full), area, screen, pointer);
            });
    }
    /// Display pixel under a screen position.
    fn to_px(&self, screen: Rect, p: Pos2) -> Vec2 {
        (p - screen.min) / self.zoom
    }
    fn widget_rect(&self, screen: Rect, w: &Widget) -> Rect {
        Rect::from_min_size(
            screen.min + vec2(w.x as f32, w.y as f32) * self.zoom,
            vec2(w.w as f32, w.h as f32) * self.zoom,
        )
    }
    fn hit_widget(&self, screen: Rect, p: Pos2) -> Option<usize> {
        let ws = self.widgets();
        (0..ws.len())
            .rev()
            .find(|&i| self.widget_rect(screen, &ws[i]).expand(2.).contains(p))
    }
    fn hit_handle(&self, screen: Rect, p: Pos2) -> Option<Handle> {
        let w = self.widgets().get(self.selected?)?;
        let r = self.widget_rect(screen, w);
        Handle::ALL.into_iter().find(|h| {
            let a = h.anchor();
            let c = r.min + vec2(r.width() * a.x, r.height() * a.y);
            Rect::from_center_size(c, Vec2::splat(12.)).contains(p)
        })
    }
    fn canvas_input(&mut self, ctx: &egui::Context, area: Rect, response: &egui::Response) {
        let screen =
            |e: &Self| Rect::from_center_size(area.center() + e.pan, Vec2::splat(240. * e.zoom));
        let (pressed, down, middle, delta, pos, origin, zoom, scroll, alt, shift) =
            ctx.input(|i| {
                (
                    i.pointer.primary_pressed(),
                    i.pointer.primary_down(),
                    i.pointer.middle_down(),
                    i.pointer.delta(),
                    i.pointer.interact_pos(),
                    i.pointer.press_origin(),
                    i.zoom_delta(),
                    i.smooth_scroll_delta,
                    i.modifiers.alt,
                    i.modifiers.shift,
                )
            });
        let space = !ctx.egui_wants_keyboard_input() && ctx.input(|i| i.key_down(egui::Key::Space));
        let hovered = response.contains_pointer();
        // Zoom around the pointer (Ctrl/⌘ + wheel or pinch), else scroll pans.
        if hovered && zoom != 1. {
            let p = pos.unwrap_or(area.center());
            let z = (self.zoom * zoom).clamp(MIN_ZOOM, MAX_ZOOM);
            let anchor = p - area.center() - self.pan;
            self.pan = p - area.center() - anchor * (z / self.zoom);
            self.zoom = z;
        } else if hovered && scroll != Vec2::ZERO {
            self.pan += scroll;
        }
        if hovered && middle {
            self.pan += delta;
            ctx.set_cursor_icon(CursorIcon::Grabbing);
        }
        let s = screen(self);
        let panning = self.tool == Tool::Hand || space;
        if pressed
            && hovered
            && let Some(p) = pos
        {
            if panning {
                self.gesture = Some(Gesture::Pan);
            } else if let Tool::Place(kind) = self.tool {
                let at = self.to_px(s, p);
                if self.place(kind, Some((at.x, at.y))) {
                    self.tab = super::Tab::Design;
                } else {
                    self.say(ctx, format!("Views support at most {MAX_WIDGETS} widgets"));
                }
                if !shift {
                    self.tool = Tool::Select;
                }
            } else if let Some((i, handle)) = self.selected.zip(self.hit_handle(s, p)) {
                self.press_snapshot = Some(self.project.clone());
                self.gesture = Some(Gesture::Resize {
                    index: i,
                    handle,
                    origin: self.widgets()[i].clone(),
                });
            } else if let Some(i) = self.hit_widget(s, p) {
                self.selected = Some(i);
                self.tab = super::Tab::Design;
                self.press_snapshot = Some(self.project.clone());
                self.gesture = Some(Gesture::Move {
                    index: i,
                    origin: self.widgets()[i].clone(),
                });
            } else {
                self.selected = None;
            }
        }
        self.guides.clear();
        let tol = if alt { 0. } else { SNAP / self.zoom };
        let drag = match (pos, origin) {
            (Some(p), Some(o)) => (p - o) / self.zoom,
            _ => Vec2::ZERO,
        };
        match self.gesture.clone() {
            Some(Gesture::Pan) if down => {
                self.pan += delta;
                ctx.set_cursor_icon(CursorIcon::Grabbing);
            }
            Some(Gesture::Move { index, origin }) if down => {
                let (w, guides) = moved(&origin, drag, self.widgets(), index, tol);
                self.widgets_mut()[index] = w;
                self.guides = guides;
                ctx.set_cursor_icon(CursorIcon::Move);
            }
            Some(Gesture::Resize {
                index,
                handle,
                origin,
            }) if down => {
                let (w, guides) = resized(&origin, handle, drag, self.widgets(), index, tol);
                self.widgets_mut()[index] = w;
                self.guides = guides;
                ctx.set_cursor_icon(handle.cursor());
            }
            Some(_) => {
                // Released (or lost) the pointer: one undo step per gesture.
                self.gesture = None;
                if let Some(before) = self.press_snapshot.take() {
                    self.record(before, false);
                    self.committed = true;
                }
            }
            None => (),
        }
        // Hover cursor.
        if self.gesture.is_none()
            && hovered
            && let Some(p) = pos
        {
            let icon = if panning {
                CursorIcon::Grab
            } else if matches!(self.tool, Tool::Place(_)) {
                CursorIcon::Crosshair
            } else if let Some(h) = self.hit_handle(s, p) {
                h.cursor()
            } else if self.hit_widget(s, p).is_some() {
                CursorIcon::Move
            } else {
                CursorIcon::Default
            };
            ctx.set_cursor_icon(icon);
        }
    }
    /// Workspace dots, the display's title bar, frame and LVGL pixels.
    fn paint_workspace(&self, p: &Painter, area: Rect, screen: Rect) {
        let z = self.zoom;
        // Dot grid every 20 display pixels, anchored to the display.
        let step = 20. * z * if z < 1. { 2. } else { 1. };
        let dot = theme::BORDER_HI.linear_multiply(0.7);
        let x0 = screen.min.x - ((screen.min.x - area.min.x) / step).floor() * step;
        let y0 = screen.min.y - ((screen.min.y - area.min.y) / step).floor() * step;
        let mut y = y0;
        while y < area.max.y {
            let mut x = x0;
            while x < area.max.x {
                p.circle_filled(pos2(x, y), 0.9, dot);
                x += step;
            }
            y += step;
        }
        // Title bar: screen name and resolution.
        let v = &self.project.views[self.view];
        let bar = Rect::from_min_size(screen.min - vec2(0., 30.), vec2(screen.width(), 22.));
        p.rect_filled(bar, 4., theme::CARD);
        let font = FontId::proportional(11.);
        let left = p.text(
            bar.left_center() + vec2(8., 0.),
            Align2::LEFT_CENTER,
            &v.name,
            font.clone(),
            theme::TEXT_2,
        );
        if bar.width() > left.width() + 90. {
            p.text(
                bar.right_center() - vec2(8., 0.),
                Align2::RIGHT_CENTER,
                "240 × 240",
                font,
                theme::MUTED,
            );
        }
        // Display bounds: the square frame buffer and the round glass.
        p.rect_filled(screen, 0., Color32::BLACK);
        if let Some(t) = &self.texture {
            p.image(
                t.id(),
                screen,
                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                Color32::WHITE,
            );
        } else {
            p.circle_filled(screen.center(), 120. * z, super::color(v.background));
        }
        p.rect_stroke(
            screen,
            0.,
            Stroke::new(1., theme::BORDER_HI),
            StrokeKind::Outside,
        );
        p.circle_stroke(
            screen.center(),
            120. * z,
            Stroke::new(1., theme::ACCENT.linear_multiply(0.18)),
        );
        // Pixel grid once pixels are large enough to edit individually.
        if z >= 6. {
            let grid = Color32::from_white_alpha(10);
            for i in 1..240 {
                let o = i as f32 * z;
                p.vline(screen.min.x + o, screen.y_range(), Stroke::new(1., grid));
                p.hline(screen.x_range(), screen.min.y + o, Stroke::new(1., grid));
            }
        }
    }
    /// Hover outline, selection box, handles, guides and placement ghost.
    fn paint_overlays(
        &self,
        p: &Painter,
        screen: Rect,
        pointer: Option<Pos2>,
        response: &egui::Response,
    ) {
        let ws = self.widgets();
        let idle = self.gesture.is_none() && self.tool == Tool::Select;
        if idle
            && let Some(i) = pointer.and_then(|q| self.hit_widget(screen, q))
            && Some(i) != self.selected
        {
            p.rect_stroke(
                self.widget_rect(screen, &ws[i]),
                0.,
                Stroke::new(1., theme::ACCENT.linear_multiply(0.6)),
                StrokeKind::Outside,
            );
        }
        if let Some(w) = self.selected.and_then(|i| ws.get(i)) {
            let r = self.widget_rect(screen, w);
            p.rect_stroke(r, 0., Stroke::new(1., theme::ACCENT), StrokeKind::Outside);
            for h in Handle::ALL {
                let a = h.anchor();
                let c = r.min + vec2(r.width() * a.x, r.height() * a.y);
                let k = Rect::from_center_size(c, Vec2::splat(7.));
                p.rect(
                    k,
                    1.,
                    Color32::WHITE,
                    Stroke::new(1., theme::ACCENT),
                    StrokeKind::Inside,
                );
            }
            let label = format!("{} × {}", w.w, w.h);
            let galley = p.layout_no_wrap(label, theme::bold(10.5), theme::ON_ACCENT);
            let badge = Rect::from_center_size(
                pos2(r.center().x, r.max.y + 16.),
                galley.size() + vec2(10., 4.),
            );
            p.rect_filled(badge, 4., theme::ACCENT);
            p.galley(badge.min + vec2(5., 2.), galley, theme::ON_ACCENT);
        }
        for &(vertical, at) in &self.guides {
            let stroke = Stroke::new(1., theme::ACCENT_2);
            if vertical {
                p.vline(screen.min.x + at * self.zoom, screen.y_range(), stroke);
            } else {
                p.hline(screen.x_range(), screen.min.y + at * self.zoom, stroke);
            }
        }
        if let (Tool::Place(kind), Some(q)) = (self.tool, pointer)
            && response.contains_pointer()
        {
            let w = default_widget(kind);
            let r = Rect::from_center_size(q, vec2(w.w as f32, w.h as f32) * self.zoom);
            p.rect(
                r,
                0.,
                theme::ACCENT.linear_multiply(0.08),
                Stroke::new(1., theme::ACCENT.linear_multiply(0.7)),
                StrokeKind::Outside,
            );
            p.text(
                r.center(),
                Align2::CENTER_CENTER,
                kind.label(),
                FontId::proportional(11.),
                theme::ACCENT,
            );
        }
    }
    /// Top and left rulers in display pixels, highlighting the selection.
    fn paint_rulers(&self, p: &Painter, full: Rect, screen: Rect) {
        let z = self.zoom;
        let top = Rect::from_min_max(full.min, pos2(full.max.x, full.min.y + RULER));
        let left = Rect::from_min_max(full.min, pos2(full.min.x + RULER, full.max.y));
        for r in [top, left] {
            p.rect_filled(r, 0., theme::PANEL);
        }
        p.hline(full.x_range(), top.max.y, Stroke::new(1., theme::BORDER));
        p.vline(left.max.x, full.y_range(), Stroke::new(1., theme::BORDER));
        let sel = self.selected.and_then(|i| self.widgets().get(i));
        if let Some(w) = sel {
            let r = self.widget_rect(screen, w);
            let band = theme::ACCENT.linear_multiply(0.16);
            p.with_clip_rect(top).rect_filled(
                Rect::from_x_y_ranges(r.x_range(), top.y_range()),
                0.,
                band,
            );
            p.with_clip_rect(left).rect_filled(
                Rect::from_x_y_ranges(left.x_range(), r.y_range()),
                0.,
                band,
            );
        }
        // Selection edges in screen points; tick labels near them are hidden.
        let edges = sel.map(|w| self.widget_rect(screen, w));
        let near = |v: f32, a: f32, b: f32| (v - a).abs() < 22. || (v - b).abs() < 22.;
        let step = ruler_step(z);
        let minor = step / 5.;
        let font = FontId::proportional(9.5);
        let tick = Stroke::new(1., theme::MUTED.linear_multiply(0.7));
        let tp = p.with_clip_rect(top.with_min_x(left.max.x));
        let first = ((top.min.x - screen.min.x) / z / minor).floor() as i32;
        let last = ((top.max.x - screen.min.x) / z / minor).ceil() as i32;
        for n in first..=last {
            let v = n as f32 * minor;
            let x = screen.min.x + v * z;
            let major = (v / step).round() * step == v;
            let len = if major { 8. } else { 4. };
            tp.vline(x, (top.max.y - len)..=top.max.y, tick);
            if major && !edges.is_some_and(|r| near(x, r.min.x, r.max.x)) {
                tp.text(
                    pos2(x + 3., top.min.y + 3.),
                    Align2::LEFT_TOP,
                    format!("{v:.0}"),
                    font.clone(),
                    theme::MUTED,
                );
            }
        }
        let lp = p.with_clip_rect(left.with_min_y(top.max.y));
        let first = ((left.min.y - screen.min.y) / z / minor).floor() as i32;
        let last = ((left.max.y - screen.min.y) / z / minor).ceil() as i32;
        for n in first..=last {
            let v = n as f32 * minor;
            let y = screen.min.y + v * z;
            let major = (v / step).round() * step == v;
            let len = if major { 8. } else { 4. };
            lp.hline((left.max.x - len)..=left.max.x, y, tick);
            if major && !edges.is_some_and(|r| near(y, r.min.y, r.max.y)) {
                // Vertical labels, as in design tools.
                let galley = lp.layout_no_wrap(format!("{v:.0}"), font.clone(), theme::MUTED);
                let pos = pos2(left.min.x + 3., y - 3.);
                lp.add(
                    egui::epaint::TextShape::new(pos, galley, theme::MUTED)
                        .with_angle(-std::f32::consts::FRAC_PI_2),
                );
            }
        }
        if let Some(w) = sel {
            let r = self.widget_rect(screen, w);
            let f = theme::bold(9.5);
            for (x, v) in [(r.min.x, w.x as i32), (r.max.x, w.x as i32 + w.w as i32)] {
                tp.text(
                    pos2(x, top.center().y + 1.),
                    Align2::CENTER_CENTER,
                    v.to_string(),
                    f.clone(),
                    theme::ACCENT,
                );
            }
            for (y, v) in [(r.min.y, w.y as i32), (r.max.y, w.y as i32 + w.h as i32)] {
                let galley = lp.layout_no_wrap(v.to_string(), f.clone(), theme::ACCENT);
                let pos = pos2(
                    left.center().x - galley.size().y / 2.,
                    y + galley.size().x / 2.,
                );
                lp.add(
                    egui::epaint::TextShape::new(pos, galley, theme::ACCENT)
                        .with_angle(-std::f32::consts::FRAC_PI_2),
                );
            }
        }
        p.rect_filled(
            Rect::from_min_size(full.min, Vec2::splat(RULER)),
            0.,
            theme::PANEL,
        );
    }
    /// Pointer coordinates, tool hints, messages and validation errors.
    fn paint_footer(&self, p: &Painter, area: Rect, screen: Rect, pointer: Option<Pos2>) {
        let font = FontId::proportional(11.5);
        let y = area.max.y - 16.;
        if let Some(q) = pointer {
            let px = self.to_px(screen, q);
            p.text(
                pos2(area.min.x + 12., y),
                Align2::LEFT_CENTER,
                format!("X {:.0}   Y {:.0}", px.x.floor(), px.y.floor()),
                font.clone(),
                theme::MUTED,
            );
        }
        let hint = match self.tool {
            Tool::Place(kind) => format!(
                "Click to place a {}  ·  Shift-click to keep the tool  ·  Esc to cancel",
                kind.label().to_lowercase()
            ),
            Tool::Hand => "Drag to pan  ·  Ctrl + wheel to zoom".into(),
            Tool::Select => match self.selected.and_then(|i| self.widgets().get(i)) {
                Some(w) => format!(
                    "{}  ·  Drag to move, handles to resize, Alt to skip snapping  ·  Arrows nudge",
                    widget_name(w)
                ),
                None => "Click a widget to select it  ·  Space-drag or wheel to pan  ·  Ctrl + wheel to zoom".into(),
            },
        };
        p.text(
            pos2(area.max.x - 12., y),
            Align2::RIGHT_CENTER,
            hint,
            font.clone(),
            theme::MUTED,
        );
        let toast = |text: &str, color: Color32| {
            let galley = p.layout_no_wrap(text.to_owned(), font.clone(), theme::TEXT);
            let r = Rect::from_center_size(
                pos2(area.center().x, area.max.y - 46.),
                galley.size() + vec2(28., 14.),
            );
            p.rect(
                r,
                8.,
                theme::PANEL,
                Stroke::new(1., color.linear_multiply(0.6)),
                StrokeKind::Inside,
            );
            p.circle_filled(r.left_center() + vec2(12., 0.), 3., color);
            p.galley(r.min + vec2(20., 7.), galley, theme::TEXT);
        };
        let now = p.ctx().input(|i| i.time);
        if let Err(e) = self.project.validate() {
            toast(&e, theme::DANGER);
        } else if !self.message.is_empty() && now - self.message_at < 5. {
            toast(&self.message, theme::ACCENT);
        } else if self.live_active {
            toast(
                "Live: edits show on the knob, and the preview follows it",
                theme::GOOD,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn widget(x: i16, y: i16, w: u16, h: u16, kind: WidgetKind) -> Widget {
        Widget {
            x,
            y,
            w,
            h,
            ..Widget::new(1, kind)
        }
    }
    #[test]
    fn moving_snaps_to_the_display_centre_and_stays_inside() {
        let o = widget(10, 10, 40, 20, WidgetKind::Rect);
        let (n, guides) = moved(&o, vec2(88., 0.), std::slice::from_ref(&o), 0, 4.);
        assert_eq!(n.x, 100, "centre 120 snaps from 118");
        assert_eq!(guides, vec![(true, 120.)]);
        let (n, _) = moved(&o, vec2(500., -500.), std::slice::from_ref(&o), 0, 0.);
        assert_eq!((n.x, n.y), (200, 0));
    }
    #[test]
    fn resizing_keeps_circles_round_and_edges_ordered() {
        let c = widget(100, 100, 40, 40, WidgetKind::Circle);
        let (n, _) = resized(&c, Handle::SE, vec2(30., 5.), &[], 9, 0.);
        assert_eq!((n.x, n.y, n.w, n.h), (100, 100, 70, 70));
        let r = widget(50, 50, 40, 40, WidgetKind::Rect);
        let (n, _) = resized(&r, Handle::W, vec2(100., 0.), &[], 9, 0.);
        assert_eq!((n.x, n.w), (89, 1));
        let (n, _) = resized(&r, Handle::N, vec2(0., -80.), &[], 9, 0.);
        assert_eq!((n.y, n.h), (0, 90));
    }
}
