//! Visual theme and small styled building blocks for SmartKnob Studio.
use egui::{
    Color32, CornerRadius, FontId, Frame, Margin, Pos2, Rect, Response, RichText, Sense, Shadow,
    Stroke, TextStyle, Ui, Vec2, epaint::Mesh,
};

/// Workspace behind the canvas.
pub const BG: Color32 = Color32::from_rgb(7, 9, 12);
/// Side and top panels.
pub const PANEL: Color32 = Color32::from_rgb(12, 16, 22);
/// Inputs, rows and grouped content.
pub const CARD: Color32 = Color32::from_rgb(20, 26, 34);
pub const CARD_HI: Color32 = Color32::from_rgb(26, 33, 44);
pub const BORDER: Color32 = Color32::from_rgb(31, 38, 50);
pub const BORDER_HI: Color32 = Color32::from_rgb(40, 48, 61);
pub const TEXT: Color32 = Color32::from_rgb(230, 234, 242);
pub const TEXT_2: Color32 = Color32::from_rgb(168, 177, 192);
pub const MUTED: Color32 = Color32::from_rgb(112, 124, 143);
/// Cyan accent for selection, focus and primary actions.
pub const ACCENT: Color32 = Color32::from_rgb(91, 224, 245);
/// Pink secondary accent for guides, live state and highlights.
pub const ACCENT_2: Color32 = Color32::from_rgb(255, 90, 110);
pub const VIOLET: Color32 = Color32::from_rgb(177, 140, 255);
pub const GOOD: Color32 = Color32::from_rgb(69, 226, 155);
pub const DANGER: Color32 = Color32::from_rgb(255, 90, 110);
pub const WARN: Color32 = Color32::from_rgb(244, 179, 74);
/// Dark text on accent fills.
pub const ON_ACCENT: Color32 = Color32::from_rgb(5, 7, 10);

const RADIUS: u8 = 6;
/// Inter SemiBold, for headings and emphasis.
pub const SEMIBOLD: &str = "semibold";

/// Install Inter as the interface font, keeping egui's fonts as fallbacks
/// for symbols Inter's Latin subset lacks.
fn fonts(ctx: &egui::Context) {
    use egui::{FontData, FontDefinitions, FontFamily};
    use std::sync::Arc;
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "Inter".into(),
        Arc::new(FontData::from_static(include_bytes!(
            "../fonts/Inter-Regular.ttf"
        ))),
    );
    fonts.font_data.insert(
        "Inter-SemiBold".into(),
        Arc::new(FontData::from_static(include_bytes!(
            "../fonts/Inter-SemiBold.ttf"
        ))),
    );
    let fallback = fonts.families[&FontFamily::Proportional].clone();
    fonts
        .families
        .get_mut(&FontFamily::Proportional)
        .unwrap()
        .insert(0, "Inter".into());
    let mut semibold = vec!["Inter-SemiBold".to_owned()];
    semibold.extend(fallback);
    fonts
        .families
        .insert(FontFamily::Name(SEMIBOLD.into()), semibold);
    ctx.set_fonts(fonts);
}

/// Inter SemiBold at `size`.
pub fn bold(size: f32) -> FontId {
    FontId::new(size, egui::FontFamily::Name(SEMIBOLD.into()))
}

pub fn apply(ctx: &egui::Context) {
    fonts(ctx);
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|style| {
        use FontId as F;
        style.text_styles = [
            (TextStyle::Heading, bold(18.)),
            (TextStyle::Body, F::proportional(13.)),
            (TextStyle::Button, F::proportional(12.5)),
            (TextStyle::Small, F::proportional(11.)),
            (TextStyle::Monospace, F::monospace(11.5)),
        ]
        .into();
        let s = &mut style.spacing;
        s.item_spacing = Vec2::new(6., 6.);
        s.button_padding = Vec2::new(10., 4.);
        s.interact_size = Vec2::new(36., 26.);
        s.slider_width = 140.;
        s.slider_rail_height = 4.;
        s.combo_width = 160.;
        s.indent = 12.;
        s.icon_width = 14.;
        s.icon_width_inner = 8.;
        let v = &mut style.visuals;
        v.dark_mode = true;
        v.override_text_color = None;
        v.panel_fill = PANEL;
        v.window_fill = PANEL;
        v.window_stroke = Stroke::new(1., BORDER_HI);
        v.window_corner_radius = CornerRadius::same(8);
        v.menu_corner_radius = CornerRadius::same(8);
        v.window_shadow = Shadow {
            offset: [0, 10],
            blur: 28,
            spread: 0,
            color: Color32::from_black_alpha(170),
        };
        v.popup_shadow = v.window_shadow;
        v.extreme_bg_color = Color32::from_rgb(10, 13, 18);
        v.faint_bg_color = CARD;
        v.hyperlink_color = ACCENT;
        v.warn_fg_color = WARN;
        v.error_fg_color = DANGER;
        v.slider_trailing_fill = true;
        v.handle_shape = egui::style::HandleShape::Circle;
        v.collapsing_header_frame = false;
        v.selection.bg_fill = ACCENT.linear_multiply(0.28);
        v.selection.stroke = Stroke::new(1., ACCENT);
        v.text_cursor.stroke = Stroke::new(1.5, ACCENT);
        let r = CornerRadius::same(RADIUS);
        let w = &mut v.widgets;
        w.noninteractive.bg_fill = CARD;
        w.noninteractive.weak_bg_fill = CARD;
        w.noninteractive.bg_stroke = Stroke::new(1., BORDER);
        w.noninteractive.fg_stroke = Stroke::new(1., TEXT_2);
        w.noninteractive.corner_radius = r;
        w.inactive.bg_fill = CARD_HI;
        w.inactive.weak_bg_fill = CARD;
        w.inactive.bg_stroke = Stroke::new(1., BORDER);
        w.inactive.fg_stroke = Stroke::new(1., TEXT);
        w.inactive.corner_radius = r;
        w.hovered.bg_fill = BORDER_HI;
        w.hovered.weak_bg_fill = CARD_HI;
        w.hovered.bg_stroke = Stroke::new(1., BORDER_HI);
        w.hovered.fg_stroke = Stroke::new(1., Color32::WHITE);
        w.hovered.corner_radius = r;
        w.hovered.expansion = 0.;
        w.active.bg_fill = ACCENT.linear_multiply(0.3);
        w.active.weak_bg_fill = ACCENT.linear_multiply(0.3);
        w.active.bg_stroke = Stroke::new(1., ACCENT);
        w.active.fg_stroke = Stroke::new(1., Color32::WHITE);
        w.active.corner_radius = r;
        w.active.expansion = 0.;
        w.open.bg_fill = CARD_HI;
        w.open.weak_bg_fill = CARD_HI;
        w.open.bg_stroke = Stroke::new(1., ACCENT.linear_multiply(0.6));
        w.open.fg_stroke = Stroke::new(1., TEXT);
        w.open.corner_radius = r;
    });
}

/// Raised, rounded content card.
pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1., BORDER))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

/// Small uppercase section label with an optional right-aligned note.
pub fn section(ui: &mut Ui, title: &str, note: Option<String>) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(title.to_uppercase())
                .font(bold(10.5))
                .extra_letter_spacing(0.6)
                .color(MUTED),
        );
        if let Some(note) = note {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(note).size(10.5).color(MUTED));
            });
        }
    });
}

/// Filled accent button for the main action in a group.
pub fn primary(ui: &mut Ui, text: &str) -> Response {
    ui.add(
        egui::Button::new(RichText::new(text).font(bold(12.5)).color(ON_ACCENT))
            .fill(ACCENT)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(RADIUS)),
    )
}

/// Outlined button for destructive or stopping actions.
pub fn danger(ui: &mut Ui, enabled: bool, text: &str) -> Response {
    ui.add_enabled(
        enabled,
        egui::Button::new(RichText::new(text).color(DANGER))
            .fill(DANGER.linear_multiply(0.06))
            .stroke(Stroke::new(1., DANGER.linear_multiply(0.45)))
            .corner_radius(CornerRadius::same(RADIUS)),
    )
}

/// Rounded status pill with a colored dot.
pub fn pill(ui: &mut Ui, text: &str, color: Color32) -> Response {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), FontId::proportional(11.5), TEXT);
    let size = Vec2::new(galley.size().x + 24., 20.);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter();
    p.rect(
        rect,
        CornerRadius::same(10),
        color.linear_multiply(0.1),
        Stroke::new(1., color.linear_multiply(0.35)),
        egui::StrokeKind::Inside,
    );
    let dot = Pos2::new(rect.left() + 10., rect.center().y);
    p.circle_filled(dot, 3., color);
    p.galley(
        Pos2::new(rect.left() + 18., rect.center().y - galley.size().y / 2.),
        galley,
        TEXT,
    );
    response
}

/// Compact tile showing a live value under a muted caption.
pub fn stat(ui: &mut Ui, caption: &str, value: String, color: Color32, width: f32) {
    Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1., BORDER))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.set_width(width);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.;
                ui.label(
                    RichText::new(caption.to_uppercase())
                        .font(bold(9.5))
                        .extra_letter_spacing(0.6)
                        .color(MUTED),
                );
                ui.label(RichText::new(value).font(bold(18.)).color(color));
            });
        });
}

/// Soft radial glow: a ring mesh fading from `alpha` at `inner` to
/// transparent at `outer`, so it blends smoothly into the background.
pub fn glow(
    painter: &egui::Painter,
    center: Pos2,
    inner: f32,
    outer: f32,
    color: Color32,
    alpha: f32,
) {
    const SEGMENTS: u32 = 96;
    const RINGS: u32 = 8;
    let mut mesh = Mesh::default();
    for ring in 0..=RINGS {
        let t = ring as f32 / RINGS as f32;
        let r = inner + (outer - inner) * t;
        // Ease out so the falloff looks like light, not a band.
        let a = alpha * (1. - t) * (1. - t);
        let c = color.gamma_multiply(a);
        for i in 0..SEGMENTS {
            let angle = i as f32 / SEGMENTS as f32 * std::f32::consts::TAU;
            mesh.colored_vertex(center + Vec2::angled(angle) * r, c);
        }
    }
    for ring in 0..RINGS {
        for i in 0..SEGMENTS {
            let j = (i + 1) % SEGMENTS;
            let (a, b) = (ring * SEGMENTS + i, ring * SEGMENTS + j);
            let (c, d) = (a + SEGMENTS, b + SEGMENTS);
            mesh.add_triangle(a, b, c);
            mesh.add_triangle(b, d, c);
        }
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// App logo: a knob with a cyan-to-pink indicator arc.
pub fn logo(ui: &mut Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let p = ui.painter();
    let c = rect.center();
    let r = size * 0.42;
    p.circle_filled(c, r, CARD);
    p.circle_stroke(c, r, Stroke::new(1., BORDER_HI));
    let steps = 24;
    let start = std::f32::consts::PI * 0.75;
    let sweep = std::f32::consts::PI * 1.5;
    for i in 0..steps {
        let t0 = i as f32 / steps as f32;
        let t1 = (i + 1) as f32 / steps as f32;
        let a0 = start + sweep * t0;
        let a1 = start + sweep * t1;
        let col = lerp(ACCENT, ACCENT_2, t0);
        p.line_segment(
            [
                c + Vec2::angled(a0) * (r - 3.),
                c + Vec2::angled(a1) * (r - 3.),
            ],
            Stroke::new(2.5, col),
        );
    }
    p.circle_filled(c + Vec2::angled(-0.9) * (r * 0.45), 2.5, ACCENT);
}

pub fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// Full-width segmented tab strip. Returns true when the selection changed.
pub fn tabs<T: PartialEq + Copy>(ui: &mut Ui, current: &mut T, items: &[(T, &str)]) -> bool {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.), Sense::hover());
    let p = ui.painter().clone();
    p.rect(
        rect,
        CornerRadius::same(7),
        BG,
        Stroke::new(1., BORDER),
        egui::StrokeKind::Inside,
    );
    let w = (rect.width() - 6.) / items.len() as f32;
    let mut changed = false;
    for (n, (value, label)) in items.iter().enumerate() {
        let r = Rect::from_min_size(
            rect.min + Vec2::new(3. + w * n as f32, 3.),
            Vec2::new(w, rect.height() - 6.),
        );
        let response = ui
            .interact(r, ui.id().with(("tab", *label)), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let active = *current == *value;
        if active {
            p.rect_filled(r, CornerRadius::same(5), CARD_HI);
        } else if response.hovered() {
            p.rect_filled(r, CornerRadius::same(5), CARD);
        }
        p.text(
            r.center(),
            egui::Align2::CENTER_CENTER,
            label.to_uppercase(),
            bold(10.),
            if active { TEXT } else { MUTED },
        );
        if response.clicked() && !active {
            *current = *value;
            changed = true;
        }
    }
    changed
}

/// Property row: a muted label in a fixed column, then the editor.
pub fn row<R>(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(84., 24.), Sense::hover());
        ui.painter().text(
            rect.left_center(),
            egui::Align2::LEFT_CENTER,
            label,
            FontId::proportional(12.),
            TEXT_2,
        );
        add(ui)
    })
    .inner
}

/// Hairline separator spanning the panel.
pub fn divider(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 9.), Sense::hover());
    ui.painter().hline(
        (rect.left() - 12.)..=(rect.right() + 12.),
        rect.center().y,
        Stroke::new(1., BORDER),
    );
}

/// Color swatch button with its hex code.
pub fn color_field(ui: &mut Ui, c: &mut u32) -> Response {
    ui.horizontal(|ui| {
        ui.spacing_mut().interact_size = Vec2::new(24., 22.);
        let mut rgb = [(*c >> 16) as u8, (*c >> 8) as u8, *c as u8];
        let response = ui.color_edit_button_srgb(&mut rgb);
        if response.changed() {
            *c = (u32::from(rgb[0]) << 16) | (u32::from(rgb[1]) << 8) | u32::from(rgb[2]);
        }
        ui.label(
            RichText::new(format!("#{:06X}", *c))
                .monospace()
                .color(TEXT_2),
        );
        response
    })
    .inner
}
