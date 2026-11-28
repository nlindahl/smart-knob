//! Right sidebar: tabbed inspector for the selected widget or screen.
use super::{Align6, Editor, Tab, clamp_widget, detent_text, layers::widget_name};
use crate::icons::{self, Icon};
use crate::theme;
use egui::{Pos2, RichText, Sense, Ui, Vec2};
use view_model::{Haptics, LedMode, MAX_WIDGETS, Mode, WidgetKind};

/// Firmware hard limit on requested voltage (SK_VOLTAGE_LIMIT).
const VOLTAGE_LIMIT: f32 = 2.5;

/// Compact numeric field with its axis letter inside, e.g. `X 20`.
fn field<N: egui::emath::Numeric>(
    ui: &mut Ui,
    prefix: &str,
    value: &mut N,
    range: std::ops::RangeInclusive<N>,
) -> egui::Response {
    ui.add_sized(
        Vec2::new(ui.available_width().min(98.), 24.),
        egui::DragValue::new(value)
            .range(range)
            .prefix(format!("{prefix}  ")),
    )
}

/// Labelled slider row with its value box.
fn slider(ui: &mut Ui, label: &str, value: &mut f32, range: std::ops::RangeInclusive<f32>) {
    theme::row(ui, label, |ui| {
        ui.spacing_mut().slider_width = (ui.available_width() - 62.).max(60.);
        ui.add(egui::Slider::new(value, range).fixed_decimals(2));
    });
}

impl Editor {
    pub(super) fn inspector(&mut self, ui: &mut Ui) {
        egui::Frame::new()
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                theme::tabs(
                    ui,
                    &mut self.tab,
                    &[
                        (Tab::Design, "Design"),
                        (Tab::Events, "Events"),
                        (Tab::Knob, "Knob"),
                        (Tab::Device, "Device"),
                    ],
                );
                ui.add_space(6.);
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| match self.tab {
                        Tab::Design => self.design_tab(ui),
                        Tab::Events => self.events_tab(ui),
                        Tab::Knob => self.knob_tab(ui),
                        Tab::Device => self.device_tab(ui),
                    });
            });
    }
    fn design_tab(&mut self, ui: &mut Ui) {
        let Some(i) = self.selected.filter(|&i| i < self.widgets().len()) else {
            self.screen_design(ui);
            return;
        };
        let w = &self.widgets()[i];
        ui.horizontal(|ui| {
            icons::paint(
                ui.painter(),
                egui::Rect::from_min_size(ui.cursor().min + Vec2::new(0., 3.), Vec2::splat(16.)),
                Icon::widget(w.kind),
                theme::ACCENT,
            );
            ui.add_space(20.);
            ui.label(
                RichText::new(widget_name(w))
                    .font(theme::bold(14.))
                    .color(theme::TEXT),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("ID {}", w.id))
                        .small()
                        .color(theme::MUTED),
                );
            });
        });
        theme::divider(ui);
        theme::section(ui, "Size", None);
        let circle = w.kind == WidgetKind::Circle;
        let w = &mut self.project.views[self.view].widgets[i];
        ui.horizontal(|ui| {
            field(ui, "W", &mut w.w, 1..=240);
            if circle {
                ui.label(RichText::new("H = W (circle)").small().color(theme::MUTED));
            } else {
                field(ui, "H", &mut w.h, 1..=240);
            }
        });
        theme::section(ui, "Position", None);
        ui.horizontal(|ui| {
            field(ui, "X", &mut w.x, 0..=239);
            field(ui, "Y", &mut w.y, 0..=239);
        });
        clamp_widget(w);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.;
            for (icon, to, tip) in [
                (Icon::AlignLeft, Align6::Left, "Align left"),
                (Icon::AlignCenterX, Align6::CenterX, "Centre horizontally"),
                (Icon::AlignRight, Align6::Right, "Align right"),
                (Icon::AlignTop, Align6::Top, "Align top"),
                (Icon::AlignCenterY, Align6::CenterY, "Centre vertically"),
                (Icon::AlignBottom, Align6::Bottom, "Align bottom"),
            ] {
                if icons::button(ui, icon, false, true, tip).clicked() {
                    self.align(i, to);
                }
            }
        });
        theme::divider(ui);
        theme::section(ui, "Style", None);
        let w = &mut self.project.views[self.view].widgets[i];
        theme::row(ui, "Color", |ui| theme::color_field(ui, &mut w.color));
        if matches!(w.kind, WidgetKind::Label | WidgetKind::Value) {
            theme::divider(ui);
            theme::section(ui, "Text", None);
            ui.add(
                egui::TextEdit::singleline(&mut w.text)
                    .hint_text(if w.kind == WidgetKind::Value {
                        "Suffix after the value, e.g. %"
                    } else {
                        "Text"
                    })
                    .char_limit(63)
                    .desired_width(f32::INFINITY),
            );
            theme::row(ui, "Font size", |ui| {
                for n in [16, 24, 32] {
                    ui.selectable_value(&mut w.font_size, n, format!("{n} px"));
                }
            });
        }
        if matches!(
            w.kind,
            WidgetKind::Value | WidgetKind::Arc | WidgetKind::Bar
        ) {
            ui.label(
                RichText::new("Shows the knob position. Set its range on the Knob tab.")
                    .small()
                    .color(theme::MUTED),
            );
        }
        theme::divider(ui);
        theme::section(ui, "Arrange", None);
        let n = self.widgets().len();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 2.;
            if icons::button(
                ui,
                Icon::Forward,
                false,
                i + 1 < n,
                "Bring forward (Ctrl+])",
            )
            .clicked()
            {
                self.restack(i, true);
            }
            if icons::button(ui, Icon::Backward, false, i > 0, "Send backward (Ctrl+[)").clicked() {
                self.restack(i, false);
            }
            if icons::button(
                ui,
                Icon::Duplicate,
                false,
                n < MAX_WIDGETS,
                "Duplicate (Ctrl+D)",
            )
            .clicked()
            {
                self.duplicate_widget(i);
            }
            ui.add_space(8.);
            if theme::danger(ui, true, "Delete").clicked() {
                self.delete_widget(i);
            }
        });
    }
    fn screen_design(&mut self, ui: &mut Ui) {
        let start = self.project.views[self.view].id == self.project.start_view;
        let v = &mut self.project.views[self.view];
        ui.horizontal(|ui| {
            icons::paint(
                ui.painter(),
                egui::Rect::from_min_size(ui.cursor().min + Vec2::new(0., 3.), Vec2::splat(16.)),
                Icon::Screen,
                theme::ACCENT,
            );
            ui.add_space(20.);
            ui.label(
                RichText::new("Screen")
                    .font(theme::bold(14.))
                    .color(theme::TEXT),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("ID {}", v.id))
                        .small()
                        .color(theme::MUTED),
                );
            });
        });
        theme::divider(ui);
        theme::row(ui, "Name", |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut v.name)
                    .hint_text("Screen name")
                    .char_limit(31)
                    .desired_width(f32::INFINITY),
            );
        });
        theme::row(ui, "Background", |ui| {
            theme::color_field(ui, &mut v.background)
        });
        theme::row(ui, "Size", |ui| {
            ui.label(RichText::new("240 × 240 round").color(theme::TEXT_2));
        });
        let id = v.id;
        theme::row(ui, "Start", |ui| {
            if start {
                ui.label(RichText::new("★ Shown after power-up").color(theme::WARN));
            } else if ui.button("Set as start screen").clicked() {
                self.project.start_view = id;
            }
        });
        theme::divider(ui);
        ui.label(
            RichText::new(
                "Select a widget on the canvas or in Layers to edit it. Add widgets with the toolbar.",
            )
            .small()
            .color(theme::MUTED),
        );
    }
    fn events_tab(&mut self, ui: &mut Ui) {
        let choices: Vec<_> = self
            .project
            .views
            .iter()
            .map(|v| (v.id, v.name.clone()))
            .collect();
        let v = &mut self.project.views[self.view];
        theme::section(ui, "Screen events", Some(v.name.clone()));
        ui.add_space(2.);
        for (event, label, target) in [
            ("PRESSED", "Short press", &mut v.on_press),
            ("LONG_PRESSED", "Long press", &mut v.on_long_press),
        ] {
            theme::card(ui, |ui| {
                ui.horizontal(|ui| {
                    theme::pill(ui, event, theme::ACCENT);
                    ui.label(RichText::new(label).color(theme::TEXT_2));
                });
                theme::row(ui, "Load screen", |ui| {
                    egui::ComboBox::from_id_salt(event)
                        .width(ui.available_width())
                        .selected_text(
                            choices
                                .iter()
                                .find(|c| c.0 == *target)
                                .map(|c| c.1.as_str())
                                .unwrap_or("Stay on this screen")
                                .to_owned(),
                        )
                        .show_ui(ui, |ui| {
                            ui.selectable_value(target, 0, "Stay on this screen");
                            for (id, name) in &choices {
                                ui.selectable_value(target, *id, name);
                            }
                        });
                });
            });
            ui.add_space(4.);
        }
        theme::card(ui, |ui| {
            ui.horizontal(|ui| {
                theme::pill(ui, "VALUE_CHANGED", theme::VIOLET);
                ui.label(RichText::new("Rotation").color(theme::TEXT_2));
            });
            ui.label(
                RichText::new(
                    "Value, Arc and Bar widgets follow the knob position automatically; the LED ring follows its mode.",
                )
                .small()
                .color(theme::MUTED),
            );
        });
        ui.add_space(6.);
        ui.label(
            RichText::new("Try the events with ▶ Simulate: click the display to press, right-click for a long press.")
                .small()
                .color(theme::MUTED),
        );
    }
    fn knob_tab(&mut self, ui: &mut Ui) {
        #[cfg(target_arch = "wasm32")]
        let curve = self.torque_curve();
        #[cfg(not(target_arch = "wasm32"))]
        let curve: Option<Vec<f32>> = None;
        let v = &mut self.project.views[self.view];
        theme::section(ui, "Motor feedback", Some(v.name.clone()));
        let h = &mut v.haptics;
        let old = h.mode;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4., 4.);
            for mode in Mode::ALL {
                ui.selectable_value(&mut h.mode, mode, mode.label());
            }
        });
        if old != h.mode {
            *h = Haptics::preset(h.mode);
            self.detent_text = detent_text(v);
        }
        let h = &mut v.haptics;
        theme::row(ui, "Presets", |ui| {
            if ui.button("Fine").clicked() {
                *h = Haptics::default();
            }
            if ui.button("Coarse").clicked() {
                *h = Haptics {
                    width_deg: 30.,
                    ..Haptics::default()
                };
            }
        });
        theme::row(ui, "Spacing °", |ui| {
            ui.spacing_mut().slider_width = (ui.available_width() - 62.).max(60.);
            ui.add(egui::Slider::new(&mut h.width_deg, 1.0..=180.).fixed_decimals(0));
        });
        slider(ui, "Strength", &mut h.strength, 0.0..=1.);
        slider(ui, "End stops", &mut h.endstop, 0.0..=1.);
        slider(ui, "Snap", &mut h.snap, 0.5..=1.5);
        slider(ui, "Damping", &mut h.damping, 0.0..=1.);
        theme::row(ui, "Click", |ui| {
            ui.spacing_mut().slider_width = (ui.available_width() - 62.).max(60.);
            ui.add(egui::Slider::new(&mut h.click, 0.0..=1.).fixed_decimals(2))
                .on_hover_text(
                    "Tick played on each detent (1.0 = 2.5 V). Independent of strength.",
                );
        });
        if let Some(curve) = &curve {
            torque_plot(ui, curve, h.width_deg);
        }
        theme::row(ui, "Initial", |ui| {
            field(ui, "", &mut h.initial, -1_000_000..=1_000_000);
        });
        if matches!(h.mode, Mode::Bounded | Mode::Switch) {
            theme::row(ui, "Range", |ui| {
                field(ui, "Min", &mut h.min, -1_000_000..=1_000_000);
                field(ui, "Max", &mut h.max, -1_000_000..=1_000_000);
            });
        }
        if h.mode == Mode::Magnetic {
            ui.label(
                RichText::new("Detent positions (comma separated)")
                    .small()
                    .color(theme::TEXT_2),
            );
            if ui
                .add(egui::TextEdit::singleline(&mut self.detent_text).desired_width(f32::INFINITY))
                .changed()
            {
                match self
                    .detent_text
                    .split(',')
                    .map(|s| s.trim().parse::<i32>())
                    .collect::<Result<Vec<_>, _>>()
                {
                    Ok(ds) => {
                        h.detents = ds;
                        self.message.clear();
                    }
                    Err(_) => {
                        self.message = "Enter integer positions separated by commas".into();
                        self.message_at = ui.ctx().input(|i| i.time);
                    }
                }
            }
        }
        theme::divider(ui);
        theme::section(ui, "72-LED ring", None);
        let l = &mut v.leds;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4., 4.);
            for mode in LedMode::ALL {
                ui.selectable_value(&mut l.mode, mode, mode.label());
            }
        });
        theme::row(ui, "Brightness", |ui| {
            ui.spacing_mut().slider_width = (ui.available_width() - 62.).max(60.);
            ui.add(egui::Slider::new(&mut l.brightness, 0..=255));
        });
        theme::row(ui, "Main", |ui| theme::color_field(ui, &mut l.color));
        theme::row(ui, "Accent / flash", |ui| {
            theme::color_field(ui, &mut l.accent)
        });
        theme::row(ui, "Ring offset", |ui| {
            ui.spacing_mut().slider_width = (ui.available_width() - 62.).max(60.);
            ui.add(egui::Slider::new(&mut l.offset, 0..=71));
        });
        ui.checkbox(&mut l.reverse, "Reverse direction");
        ui.checkbox(&mut l.press_flash, "Flash on press");
        ui.checkbox(&mut l.mode_flash, "Flash on screen change");
        ui.label(
            RichText::new("Brightness is limited by a device current budget.")
                .small()
                .color(theme::MUTED),
        );
    }
    fn device_tab(&mut self, ui: &mut Ui) {
        theme::section(ui, "Device", None);
        #[cfg(not(target_arch = "wasm32"))]
        ui.label(RichText::new("USB is available in the browser build.").color(theme::MUTED));
        #[cfg(target_arch = "wasm32")]
        self.device_card(ui);
    }
    #[cfg(target_arch = "wasm32")]
    fn device_card(&mut self, ui: &mut Ui) {
        use crate::browser;
        let connected = browser::connected();
        ui.horizontal_wrapped(|ui| {
            if connected {
                theme::pill(ui, "Connected", theme::GOOD);
            } else {
                theme::pill(ui, "Not connected", theme::MUTED);
            }
            if self.live_active && browser::live_pending() {
                theme::pill(ui, "Syncing…", theme::WARN);
            }
        });
        ui.label(RichText::new(browser::status()).small().color(theme::MUTED));
        ui.horizontal_wrapped(|ui| {
            if !connected && theme::primary(ui, "Connect USB").clicked() {
                browser::connect();
            }
            if ui.button("Install firmware").clicked() {
                browser::install_firmware();
            }
        });
        ui.checkbox(&mut self.live, "Live sync with device");
        ui.label(
            RichText::new(
                "Edits appear on the knob as you make them (RAM only). Turning or pressing the knob updates the editor.",
            )
            .small()
            .color(theme::MUTED),
        );
        ui.horizontal_wrapped(|ui| {
            if !self.live && ui.button("Test views").clicked() {
                match self.project.bundle() {
                    Ok(b) => browser::upload(&b, false),
                    Err(e) => self.message = e,
                }
            }
            if theme::primary(ui, "Save to device").clicked() {
                match self.project.bundle() {
                    Ok(b) => browser::upload(&b, true),
                    Err(e) => self.message = e,
                }
            }
            if !self.live && ui.button("Show selected view").clicked() {
                browser::command(5, &self.project.views[self.view].id.to_le_bytes());
            }
        });
        theme::divider(ui);
        theme::section(ui, "Motor", None);
        ui.horizontal_wrapped(|ui| {
            if ui.button("Calibrate motor").clicked() {
                browser::command(7, &[]);
            }
            if ui.button("Tare press").clicked() {
                browser::command(8, &[]);
            }
            if theme::danger(ui, true, "Stop motor").clicked() {
                browser::command(10, &[]);
            }
            if ui.button("Enable motor").clicked() {
                browser::command(11, &[]);
            }
        });
        ui.label(
            RichText::new("Leave the knob untouched during calibration.")
                .small()
                .color(theme::MUTED),
        );
        let state = browser::telemetry().to_vec();
        if connected && state.len() >= 8 {
            let faults = state[3] as u8;
            ui.horizontal_wrapped(|ui| {
                let (text, color) = match state[4] as u8 {
                    2 => ("Calibrated", theme::GOOD),
                    1 => ("Calibrating…", theme::WARN),
                    _ => ("Not calibrated", theme::MUTED),
                };
                theme::pill(ui, text, color);
                if faults == 0 {
                    theme::pill(ui, "No faults", theme::GOOD);
                } else {
                    theme::pill(ui, &format!("Faults {faults}"), theme::DANGER);
                }
                theme::pill(ui, &format!("Loop {:.0} µs", state[6]), theme::VIOLET);
            });
            if faults & 1 != 0 {
                ui.label(
                    RichText::new(
                        "Encoder read fault: motor disabled until valid readings return and the fault is cleared.",
                    )
                    .small()
                    .color(theme::DANGER),
                );
            }
            let diagnostic = browser::diagnostics();
            if diagnostic.contains("field=2 ") {
                ui.label(
                    RichText::new("Encoder warning: weak magnetic field. Check magnet alignment if tracking is unreliable.")
                        .small()
                        .color(theme::WARN),
                );
            } else if diagnostic.contains("field=1 ") {
                ui.label(
                    RichText::new("Encoder warning: strong magnetic field. Check magnet alignment if tracking is unreliable.")
                        .small()
                        .color(theme::WARN),
                );
            }
            if !diagnostic.is_empty() {
                egui::CollapsingHeader::new(RichText::new("Diagnostics").color(theme::MUTED)).show(
                    ui,
                    |ui| {
                        ui.add(
                            egui::Label::new(RichText::new(diagnostic).monospace().small())
                                .selectable(true),
                        );
                    },
                );
            }
        }
    }
    /// Torque curve of the selected view, recomputed only when it changes.
    #[cfg(target_arch = "wasm32")]
    fn torque_curve(&mut self) -> Option<Vec<f32>> {
        let bundle = self.project.bundle().ok()?;
        let id = self.project.views[self.view].id;
        if self.curve.0 != bundle || self.curve.1 != id {
            let data = crate::browser::curve(&bundle, id).to_vec();
            self.curve = (bundle, id, data);
        }
        (self.curve.2.len() > 2).then(|| self.curve.2.clone())
    }
}

/// Plot of requested motor voltage against angle while turning forward:
/// negative pulls back toward the detent, spikes are clicks, end stops push.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn torque_plot(ui: &mut Ui, data: &[f32], width_deg: f32) {
    let (from, to, samples) = (data[0], data[1], &data[2..]);
    ui.add_space(2.);
    ui.label(
        RichText::new("Torque while turning forward")
            .small()
            .color(theme::TEXT_2),
    );
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 96.), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect(
        rect,
        6.,
        theme::BG,
        egui::Stroke::new(1., theme::BORDER),
        egui::StrokeKind::Inside,
    );
    let peak = samples
        .iter()
        .fold(0.5f32, |m, v| m.max(v.abs()))
        .min(VOLTAGE_LIMIT);
    let x = |deg: f32| rect.left() + (deg - from) / (to - from) * rect.width();
    let y = |v: f32| rect.center().y - v / peak * (rect.height() * 0.42);
    // Detent centres.
    if width_deg > 0. && to > from {
        let mut d = (from / width_deg).ceil() * width_deg;
        while d <= to {
            p.line_segment(
                [
                    Pos2::new(x(d), rect.top() + 6.),
                    Pos2::new(x(d), rect.bottom() - 6.),
                ],
                egui::Stroke::new(1., theme::BORDER),
            );
            d += width_deg;
        }
    }
    p.line_segment(
        [
            Pos2::new(rect.left(), y(0.)),
            Pos2::new(rect.right(), y(0.)),
        ],
        egui::Stroke::new(1., theme::MUTED.linear_multiply(0.5)),
    );
    let n = samples.len().max(2) - 1;
    let points: Vec<Pos2> = samples
        .iter()
        .enumerate()
        .map(|(i, v)| Pos2::new(x(from + (to - from) * i as f32 / n as f32), y(*v)))
        .collect();
    p.add(egui::Shape::line(
        points,
        egui::Stroke::new(1.5, theme::ACCENT),
    ));
    let label = |pos: Pos2, align: egui::Align2, text: String| {
        p.text(
            pos,
            align,
            text,
            egui::FontId::proportional(10.),
            theme::MUTED,
        );
    };
    label(
        rect.left_top() + Vec2::new(6., 4.),
        egui::Align2::LEFT_TOP,
        format!("+{peak:.1} V"),
    );
    label(
        rect.left_bottom() + Vec2::new(6., -4.),
        egui::Align2::LEFT_BOTTOM,
        format!("{from:.0}°"),
    );
    label(
        rect.right_bottom() + Vec2::new(-6., -4.),
        egui::Align2::RIGHT_BOTTOM,
        format!("{to:.0}°"),
    );
    response.on_hover_text(
        "Motor request while turning the knob slowly forward, from the firmware's haptics code. \
         Below the line pulls back toward a detent; spikes are clicks; end stops push back hard.",
    );
}
