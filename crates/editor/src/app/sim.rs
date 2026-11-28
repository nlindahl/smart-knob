//! LVGL preview updates and the interactive knob simulator.
use super::{Editor, Gesture, color};
use crate::theme;
use egui::{Color32, Pos2, Rect, RichText, Sense, Vec2, vec2};
use view_model::Haptics;

/// Short description of a view's haptics, e.g. "Detents · 6°".
pub(super) fn mode_summary(h: &Haptics) -> String {
    use view_model::Mode;
    match h.mode {
        Mode::Free => "Free spin".into(),
        Mode::Switch => "Switch".into(),
        Mode::Bounded => format!("Bounded {}…{} · {:.0}°", h.min, h.max, h.width_deg),
        Mode::Magnetic => format!("Magnetic · {} stops", h.detents.len()),
        Mode::Detent => format!("Detents · {:.0}°", h.width_deg),
    }
}

/// Average color of the lit LEDs, for the ambient glow.
fn average_ring(ring: &[u8]) -> Option<Color32> {
    if ring.len() != 216 {
        return None;
    }
    let (mut r, mut g, mut b, mut n) = (0u32, 0u32, 0u32, 0u32);
    for px in ring.as_chunks::<3>().0 {
        if px.iter().any(|&c| c > 8) {
            r += px[0] as u32;
            g += px[1] as u32;
            b += px[2] as u32;
            n += 1;
        }
    }
    if n == 0 {
        return None;
    }
    let max = (r / n).max(g / n).max(b / n).max(1);
    let k = 255. / max as f32;
    Some(Color32::from_rgb(
        ((r / n) as f32 * k) as u8,
        ((g / n) as f32 * k) as u8,
        ((b / n) as f32 * k) as u8,
    ))
}

impl Editor {
    /// Run the firmware's control loop and LVGL renderer for this frame.
    /// `smooth` filters the texture; large zooms show crisp pixels.
    pub(super) fn update_preview(&mut self, _ctx: &egui::Context, _ms: u32, _smooth: bool) {
        #[cfg(target_arch = "wasm32")]
        if let Ok(bundle) = self.project.bundle() {
            use crate::browser;
            let v = &self.project.views[self.view];
            if !self.live_active {
                let sim =
                    browser::simulate(&bundle, v.id, self.angle_deg.to_radians(), false, false)
                        .to_vec();
                if sim.len() >= 3 {
                    self.position = sim[0] as i32;
                    self.sub = sim[1];
                    self.voltage = sim[2];
                }
            }
            let pixels = browser::render(
                &bundle,
                v.id,
                self.position,
                self.sub,
                _ms,
                self.flash_until,
            )
            .to_vec();
            if pixels.len() == 240 * 240 * 4 {
                let image = egui::ColorImage::from_rgba_unmultiplied([240, 240], &pixels);
                let options = if _smooth {
                    egui::TextureOptions::LINEAR
                } else {
                    egui::TextureOptions::NEAREST
                };
                if let Some(texture) = self.texture.as_mut() {
                    texture.set(image, options);
                } else {
                    self.texture = Some(_ctx.load_texture("lvgl", image, options));
                }
            }
            self.ring = browser::ring().to_vec();
            self.last_bundle = bundle;
        }
    }
    /// Follow the connected knob's view, position and motor request.
    #[cfg(target_arch = "wasm32")]
    pub(super) fn follow_device(&mut self) {
        use crate::browser;
        let state = browser::telemetry().to_vec();
        if !(browser::connected() && state.len() >= 8) {
            self.device_view = 0;
            return;
        }
        if !self.live_active {
            return;
        }
        // Follow the device only when it changes view by itself (knob
        // press), so editor clicks aren't overridden while the select
        // request is in flight.
        let device_view = state[0] as u16;
        if device_view != self.device_view {
            self.device_view = device_view;
            if let Some(i) = self.project.views.iter().position(|v| v.id == device_view)
                && i != self.view
            {
                self.view = i;
                self.selected = None;
                self.gesture = None;
                self.synced_view = device_view;
            }
        }
        self.position = state[1] as i32;
        self.sub = state[2];
        self.voltage = state[5];
    }
    pub(super) fn simulator(&mut self, root: &mut egui::Ui, ms: u32) {
        let ctx = root.ctx().clone();
        self.update_preview(&ctx, ms, true);
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(theme::BG)
                    .inner_margin(egui::Margin::same(20)),
            )
            .show(root, |ui| {
                let v = &self.project.views[self.view];
                let target = |id: u16| {
                    self.project
                        .views
                        .iter()
                        .find(|v| v.id == id)
                        .map_or("stays here".to_owned(), |v| format!("opens {}", v.name))
                };
                let (press, long) = (target(v.on_press), target(v.on_long_press));
                ui.horizontal(|ui| {
                    theme::pill(ui, "SIMULATOR", theme::ACCENT_2);
                    ui.label(
                        RichText::new(&v.name)
                            .font(theme::bold(18.))
                            .color(theme::TEXT),
                    );
                    theme::pill(ui, &mode_summary(&v.haptics), theme::ACCENT);
                });
                ui.label(
                    RichText::new(if self.live_active {
                        "Live: the preview follows the connected knob."
                    } else {
                        "Drag around the bezel or scroll to turn. Click the display to press, right-click for a long press. Esc returns to design."
                    })
                    .color(theme::MUTED),
                );
                let side =
                    (ui.available_width().min(ui.available_height() - 200.)).clamp(240., 560.);
                let (area, _) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), side), Sense::hover());
                let area = Rect::from_center_size(area.center(), Vec2::splat(side));
                let response = ui.interact(area, ui.id().with("knob"), Sense::click_and_drag());
                self.knob_input(&ctx, &response, area.center(), ms);
                self.paint_knob(ui, area, side);
                // Interaction overlay: what the knob's inputs do here.
                let p = ui.painter();
                let hint_y = area.max.y - side * 0.02;
                for (n, text) in [
                    format!("Click to press: {press}"),
                    format!("Right-click to long press: {long}"),
                ]
                .into_iter()
                .enumerate()
                {
                    let galley = p.layout_no_wrap(
                        text,
                        egui::FontId::proportional(11.),
                        theme::TEXT,
                    );
                    let x = if n == 0 {
                        area.left() + side * 0.02
                    } else {
                        area.right() - side * 0.02 - galley.size().x - 16.
                    };
                    let r = Rect::from_min_size(
                        Pos2::new(x, hint_y - 22.),
                        galley.size() + vec2(16., 8.),
                    );
                    p.rect(
                        r,
                        6.,
                        theme::PANEL,
                        egui::Stroke::new(1., theme::ACCENT_2.linear_multiply(0.5)),
                        egui::StrokeKind::Inside,
                    );
                    p.galley(r.min + vec2(8., 4.), galley, theme::TEXT);
                }
                ui.add_space(10.);
                self.sim_controls(ui, side, ms);
            });
    }
    /// Turn by dragging around the bezel or scrolling; click to press.
    fn knob_input(&mut self, ctx: &egui::Context, response: &egui::Response, c: Pos2, ms: u32) {
        if self.live_active {
            return;
        }
        let angle = |p: Pos2| (p - c).angle().to_degrees();
        if response.drag_started()
            && let Some(p) = response.interact_pointer_pos()
        {
            self.gesture = Some(Gesture::Rotate { last: angle(p) });
        }
        if let (Some(Gesture::Rotate { last }), Some(p)) =
            (self.gesture.clone(), response.interact_pointer_pos())
            && response.dragged()
        {
            let now = angle(p);
            let mut d = now - last;
            if d > 180. {
                d -= 360.;
            } else if d < -180. {
                d += 360.;
            }
            self.angle_deg = (self.angle_deg + d).clamp(-7200., 7200.);
            self.gesture = Some(Gesture::Rotate { last: now });
            ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
        }
        if response.drag_stopped() {
            self.gesture = None;
        }
        if response.hovered() {
            let scroll = ctx.input(|i| i.smooth_scroll_delta.y);
            if scroll != 0. {
                self.angle_deg = (self.angle_deg - scroll * 0.3).clamp(-7200., 7200.);
            }
            if self.gesture.is_none() {
                ctx.set_cursor_icon(egui::CursorIcon::Grab);
            }
        }
        if response.clicked() {
            self.navigate(false, ms);
        }
        if response.secondary_clicked() {
            self.navigate(true, ms);
        }
    }
    /// The hardware mockup: glow, bezel, LVGL display and LED ring.
    fn paint_knob(&self, ui: &egui::Ui, area: Rect, side: f32) {
        let painter = ui.painter();
        let c = area.center();
        let scale = side / 300.;
        let screen = Rect::from_center_size(c, Vec2::splat(240. * scale));
        // Ambient glow in the average lit LED color, else the accent.
        let glow_color = average_ring(&self.ring).unwrap_or(theme::ACCENT);
        theme::glow(painter, c, side * 0.5, side * 0.68, glow_color, 0.3);
        // Machined bezel: layered rings with a light rim.
        painter.circle_filled(c, side * 0.5, Color32::from_rgb(18, 22, 29));
        painter.circle_stroke(
            c,
            side * 0.5,
            egui::Stroke::new(2., Color32::from_rgb(52, 60, 74)),
        );
        painter.circle_filled(c, side * 0.47, Color32::from_rgb(10, 13, 18));
        painter.circle_stroke(
            c,
            side * 0.47,
            egui::Stroke::new(1., Color32::from_rgb(31, 38, 50)),
        );
        // Indicator notch on the rim at the simulated angle.
        let a = self.angle_deg.to_radians() - std::f32::consts::FRAC_PI_2;
        painter.circle_filled(
            c + Vec2::angled(a) * side * 0.485,
            2.5 * scale,
            theme::TEXT_2,
        );
        if let Some(t) = &self.texture {
            painter.image(
                t.id(),
                screen,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.)),
                Color32::WHITE,
            );
        } else {
            painter.circle_filled(
                c,
                120. * scale,
                color(self.project.views[self.view].background),
            );
            painter.text(
                c,
                egui::Align2::CENTER_CENTER,
                "Loading LVGL preview…",
                egui::FontId::proportional(16.),
                Color32::WHITE,
            );
        }
        painter.circle_stroke(
            c,
            121. * scale,
            egui::Stroke::new(1.5, Color32::from_black_alpha(160)),
        );
        for i in 0..72 {
            let a = i as f32 * std::f32::consts::TAU / 72. - std::f32::consts::FRAC_PI_2;
            let p = c + Vec2::new(a.cos(), a.sin()) * (137. * scale);
            let lit = if self.ring.len() == 216 {
                Color32::from_rgb(self.ring[i * 3], self.ring[i * 3 + 1], self.ring[i * 3 + 2])
            } else {
                Color32::BLACK
            };
            let level = lit.r().max(lit.g()).max(lit.b());
            if level > 8 {
                // Boost so dim firmware values still read as lit, and add a halo.
                let boost = 255. / level as f32;
                let bright = Color32::from_rgb(
                    (lit.r() as f32 * boost) as u8,
                    (lit.g() as f32 * boost) as u8,
                    (lit.b() as f32 * boost) as u8,
                );
                let a = 0.25 + 0.75 * level as f32 / 255.;
                painter.circle_filled(p, 7. * scale, bright.gamma_multiply(0.18 * a));
                painter.circle_filled(p, 4.5 * scale, bright.gamma_multiply(0.35 * a));
                painter.circle_filled(p, 2.8 * scale, bright.gamma_multiply(a));
            } else {
                painter.circle_filled(p, 2.6 * scale, Color32::from_rgb(28, 34, 44));
            }
        }
    }
    /// Rotation slider, detent and press buttons, and live readouts.
    fn sim_controls(&mut self, ui: &mut egui::Ui, side: f32, ms: u32) {
        let controls_width = side.max(460.);
        ui.vertical_centered(|ui| {
            ui.set_max_width(controls_width);
            theme::card(ui, |ui| {
                if self.live_active {
                    ui.horizontal_wrapped(|ui| {
                        theme::pill(ui, "Live from the knob", theme::GOOD);
                        ui.label(
                            RichText::new("Turn or press the knob to drive the preview.")
                                .color(theme::MUTED),
                        );
                    });
                } else {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().slider_width = (controls_width - 150.).max(160.);
                        ui.add(
                            egui::Slider::new(&mut self.angle_deg, -720.0..=720.)
                                .text("Rotation °"),
                        );
                    });
                }
                ui.horizontal_wrapped(|ui| {
                    if !self.live_active {
                        let step = self.project.views[self.view].haptics.width_deg;
                        if ui.button("− Detent").on_hover_text("Left arrow key").clicked() {
                            self.angle_deg -= step;
                        }
                        if ui.button("+ Detent").on_hover_text("Right arrow key").clicked() {
                            self.angle_deg += step;
                        }
                    }
                    if theme::primary(ui, "Press").on_hover_text("Enter").clicked() {
                        self.navigate(false, ms);
                    }
                    if ui.button("Long press").on_hover_text("Shift+Enter").clicked() {
                        self.navigate(true, ms);
                    }
                    if !self.live_active && ui.button("Reset").clicked() {
                        self.angle_deg = 0.;
                        self.last_bundle.clear();
                        #[cfg(target_arch = "wasm32")]
                        crate::browser::reset();
                    }
                });
                ui.horizontal(|ui| {
                    let w = (controls_width - 84.) / 3.;
                    theme::stat(ui, "Position", self.position.to_string(), theme::TEXT, w);
                    theme::stat(ui, "Fraction", format!("{:+.2}", self.sub), theme::ACCENT, w);
                    theme::stat(
                        ui,
                        "Motor request",
                        format!("{:+.2} V", self.voltage),
                        theme::VIOLET,
                        w,
                    );
                });
                ui.label(
                    RichText::new(
                        "The display runs the firmware's LVGL renderer. Feel feedback on the connected knob.",
                    )
                    .small()
                    .color(theme::MUTED),
                );
            });
        });
    }
}
