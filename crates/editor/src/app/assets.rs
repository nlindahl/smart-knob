//! Assets library: reusable components, the project's colors and fonts.
use super::{Editor, Tab, color, next_id};
use crate::icons::{self, Icon};
use crate::theme;
use egui::{
    Align2, Color32, FontId, Painter, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2, pos2, vec2,
};
use serde::{Deserialize, Serialize};
use view_model::{MAX_WIDGETS, Project, Widget, WidgetKind};

#[cfg(target_arch = "wasm32")]
const ASSETS_KEY: &str = "smartknob.assets.v1";
const MAX_COMPONENTS: usize = 24;
const MAX_SWATCHES: usize = 24;

/// A named group of widgets that can be dropped onto any screen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Component {
    pub name: String,
    pub widgets: Vec<Widget>,
}

/// The user's saved assets, kept in browser storage across projects.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(super) struct Library {
    pub components: Vec<Component>,
    pub colors: Vec<u32>,
}

fn widget(
    kind: WidgetKind,
    (x, y, w, h): (i16, i16, u16, u16),
    c: u32,
    font: u8,
    text: &str,
) -> Widget {
    Widget {
        id: 1,
        kind,
        x,
        y,
        w,
        h,
        color: c,
        font_size: font,
        text: text.into(),
    }
}

/// Components that ship with the editor.
pub(super) fn builtins() -> Vec<Component> {
    use WidgetKind::*;
    let c = |name: &str, widgets: Vec<Widget>| Component {
        name: name.into(),
        widgets,
    };
    vec![
        c(
            "Gauge",
            vec![
                widget(Arc, (20, 20, 200, 200), 0x5be0f5, 16, ""),
                widget(Value, (45, 95, 150, 45), 0xffffff, 32, ""),
                widget(Label, (20, 150, 200, 24), 0x8a96ad, 16, "Level"),
            ],
        ),
        c(
            "Big value",
            vec![widget(Value, (45, 98, 150, 45), 0xffffff, 32, "")],
        ),
        c(
            "Title",
            vec![widget(Label, (20, 60, 200, 30), 0xe6eaf2, 24, "Title")],
        ),
        c(
            "Progress bar",
            vec![widget(Bar, (50, 172, 140, 10), 0x5be0f5, 16, "")],
        ),
        c(
            "Status dot",
            vec![widget(Circle, (114, 196, 12, 12), 0x45e29b, 16, "")],
        ),
        c(
            "Card",
            vec![
                widget(Rect, (40, 80, 160, 80), 0x1a212c, 16, ""),
                widget(Label, (50, 108, 140, 24), 0xffffff, 16, "Card"),
            ],
        ),
    ]
}

/// Distinct colors used anywhere in the project, most used first.
pub(super) fn project_colors(p: &Project) -> Vec<u32> {
    let mut counts: Vec<(u32, usize)> = vec![];
    let mut add = |c: u32| match counts.iter_mut().find(|(k, _)| *k == c) {
        Some((_, n)) => *n += 1,
        None => counts.push((c, 1)),
    };
    for v in &p.views {
        add(v.background);
        add(v.leds.color);
        for w in &v.widgets {
            add(w.color);
        }
    }
    counts.sort_by_key(|&(_, n)| std::cmp::Reverse(n));
    counts.into_iter().map(|(c, _)| c).collect()
}

/// Paint a component's widgets, fitted into `rect`.
fn thumbnail(p: &Painter, rect: Rect, widgets: &[Widget]) {
    p.rect_filled(rect, 6., Color32::from_rgb(4, 6, 9));
    let Some(bounds) = widgets
        .iter()
        .map(|w| Rect::from_min_size(pos2(w.x as f32, w.y as f32), vec2(w.w as f32, w.h as f32)))
        .reduce(|a, b| a.union(b))
    else {
        return;
    };
    let inner = rect.shrink(10.);
    let s = (inner.width() / bounds.width())
        .min(inner.height() / bounds.height())
        .min(1.);
    let o = inner.center() - bounds.center().to_vec2() * s;
    let p = p.with_clip_rect(rect);
    for w in widgets {
        let r = Rect::from_min_size(
            o + vec2(w.x as f32, w.y as f32) * s,
            vec2(w.w as f32, w.h as f32) * s,
        );
        let c = color(w.color);
        match w.kind {
            WidgetKind::Label | WidgetKind::Value => {
                let text = if w.kind == WidgetKind::Value {
                    format!("42{}", w.text)
                } else {
                    w.text.clone()
                };
                let size = (w.font_size as f32 * s).max(7.);
                p.text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    text,
                    FontId::proportional(size),
                    c,
                );
            }
            WidgetKind::Arc => {
                let n = 32;
                let (a0, a1) = (std::f32::consts::PI * 0.75, std::f32::consts::PI * 2.25);
                let pts: Vec<Pos2> = (0..=n)
                    .map(|i| {
                        r.center()
                            + Vec2::angled(a0 + (a1 - a0) * i as f32 / n as f32)
                                * (r.width().min(r.height()) / 2. - 3.)
                    })
                    .collect();
                p.add(egui::Shape::line(
                    pts.clone(),
                    Stroke::new(4. * s.max(0.5), theme::BORDER_HI),
                ));
                p.add(egui::Shape::line(
                    pts[..n / 2].to_vec(),
                    Stroke::new(4. * s.max(0.5), c),
                ));
            }
            WidgetKind::Bar => {
                let radius = r.height() / 2.;
                p.rect_filled(r, radius, theme::BORDER_HI);
                p.rect_filled(r.with_max_x(r.left() + r.width() * 0.6), radius, c);
            }
            WidgetKind::Rect => {
                p.rect_filled(r, 2., c);
            }
            WidgetKind::Circle => {
                p.circle_filled(r.center(), r.width() / 2., c);
            }
        }
    }
}

impl Editor {
    pub(super) fn load_library(&mut self) {
        #[cfg(target_arch = "wasm32")]
        if let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok().flatten())
            && let Ok(Some(json)) = storage.get_item(ASSETS_KEY)
            && let Ok(lib) = serde_json::from_str::<Library>(&json)
        {
            self.library = lib;
        }
    }
    fn save_library(&self) {
        #[cfg(target_arch = "wasm32")]
        if let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok().flatten())
            && let Ok(json) = serde_json::to_string(&self.library)
        {
            let _ = storage.set_item(ASSETS_KEY, &json);
        }
    }
    /// Add a component's widgets to the current screen, at their saved
    /// positions. Fails without changes if the screen lacks room.
    pub(super) fn insert_component(&mut self, c: &Component) -> bool {
        let ws = self.widgets_mut();
        if ws.len() + c.widgets.len() > MAX_WIDGETS {
            return false;
        }
        for w in &c.widgets {
            let mut w = w.clone();
            w.id = next_id(ws, |w| w.id);
            super::clamp_widget(&mut w);
            ws.push(w);
        }
        self.selected = Some(ws.len() - 1);
        true
    }
    /// Save widgets (the selection, or the whole screen) as a component.
    pub(super) fn save_component(&mut self, whole_screen: bool) {
        let widgets = match (whole_screen, self.selected) {
            (false, Some(i)) => vec![self.widgets()[i].clone()],
            _ => self.widgets().clone(),
        };
        if widgets.is_empty() {
            return;
        }
        let name = if whole_screen || widgets.len() > 1 {
            self.project.views[self.view].name.clone()
        } else {
            super::layers::widget_name(&widgets[0])
        };
        if self.library.components.len() >= MAX_COMPONENTS {
            self.library.components.remove(0);
        }
        self.library.components.push(Component { name, widgets });
        self.save_library();
    }
    /// Apply a color to the selected widget, or the screen background.
    fn apply_color(&mut self, c: u32) {
        match self.selected.filter(|&i| i < self.widgets().len()) {
            Some(i) => self.widgets_mut()[i].color = c,
            None => self.project.views[self.view].background = c,
        }
    }
    pub(super) fn assets(&mut self, ui: &mut Ui) {
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                self.components(ui);
                theme::divider(ui);
                self.colors(ui);
                theme::divider(ui);
                self.fonts(ui);
            });
    }
    fn components(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            theme::section(ui, "Components", None);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 0.;
                let any = !self.widgets().is_empty();
                if icons::button(
                    ui,
                    Icon::Screen,
                    false,
                    any,
                    "Save this screen's widgets as a component",
                )
                .clicked()
                {
                    self.save_component(true);
                }
                let sel = self.selected.is_some();
                if icons::button(
                    ui,
                    Icon::Plus,
                    false,
                    sel,
                    "Save the selected widget as a component",
                )
                .clicked()
                {
                    self.save_component(false);
                }
            });
        });
        let saved: Vec<(Component, Option<usize>)> = self
            .library
            .components
            .iter()
            .cloned()
            .enumerate()
            .map(|(i, c)| (c, Some(i)))
            .rev()
            .chain(builtins().into_iter().map(|c| (c, None)))
            .collect();
        let mut insert = None;
        let mut delete = None;
        let w = (ui.available_width() - 8.) / 2.;
        for pair in saved.chunks(2) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.;
                for (c, slot) in pair {
                    let (rect, response) = ui.allocate_exact_size(vec2(w, 92.), Sense::click());
                    let p = ui.painter();
                    let thumb = rect.with_max_y(rect.max.y - 20.);
                    thumbnail(p, thumb, &c.widgets);
                    let stroke = if response.hovered() {
                        Stroke::new(1., theme::ACCENT)
                    } else {
                        Stroke::new(1., theme::BORDER)
                    };
                    p.rect_stroke(thumb, 6., stroke, egui::StrokeKind::Inside);
                    p.text(
                        pos2(rect.left() + 2., rect.max.y - 9.),
                        Align2::LEFT_CENTER,
                        &c.name,
                        FontId::proportional(11.5),
                        theme::TEXT_2,
                    );
                    if slot.is_some() {
                        p.text(
                            pos2(rect.right() - 2., rect.max.y - 9.),
                            Align2::RIGHT_CENTER,
                            "Saved",
                            FontId::proportional(10.),
                            theme::ACCENT,
                        );
                    }
                    let response = response
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text(format!(
                            "Add {} widget{} to this screen",
                            c.widgets.len(),
                            if c.widgets.len() == 1 { "" } else { "s" }
                        ));
                    if response.clicked() {
                        insert = Some(c.clone());
                    }
                    if let Some(i) = slot {
                        response.context_menu(|ui| {
                            if ui
                                .button(RichText::new("Remove from library").color(theme::DANGER))
                                .clicked()
                            {
                                delete = Some(*i);
                            }
                        });
                    }
                }
            });
        }
        if let Some(c) = insert {
            if self.insert_component(&c) {
                self.tab = Tab::Design;
            } else {
                self.say(
                    ui.ctx(),
                    format!("Not enough room: screens hold {MAX_WIDGETS} widgets"),
                );
            }
        }
        if let Some(i) = delete {
            self.library.components.remove(i);
            self.save_library();
        }
        ui.label(
            RichText::new("Click to add to this screen. Saved components are kept in this browser for all projects; right-click to remove.")
                .small()
                .color(theme::MUTED),
        );
    }
    fn colors(&mut self, ui: &mut Ui) {
        let used = project_colors(&self.project);
        ui.horizontal(|ui| {
            theme::section(ui, "Colors", None);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let sel = self
                    .selected
                    .and_then(|i| self.widgets().get(i))
                    .map(|w| w.color);
                let full = self.library.colors.len() >= MAX_SWATCHES;
                if icons::button(
                    ui,
                    Icon::Plus,
                    false,
                    sel.is_some() && !full,
                    "Save the selected widget's color",
                )
                .clicked()
                    && let Some(c) = sel
                    && !self.library.colors.contains(&c)
                {
                    self.library.colors.push(c);
                    self.save_library();
                }
            });
        });
        let mut apply = None;
        let mut remove = None;
        for (title, list, saved) in [
            ("Saved", self.library.colors.clone(), true),
            ("In this project", used, false),
        ] {
            if list.is_empty() {
                continue;
            }
            ui.label(RichText::new(title).small().color(theme::MUTED));
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6., 6.);
                for (i, c) in list.iter().enumerate() {
                    let (rect, response) = ui.allocate_exact_size(Vec2::splat(24.), Sense::click());
                    ui.painter().rect(
                        rect,
                        5.,
                        color(*c),
                        Stroke::new(
                            1.,
                            if response.hovered() {
                                theme::ACCENT
                            } else {
                                theme::BORDER_HI
                            },
                        ),
                        egui::StrokeKind::Inside,
                    );
                    let response = response
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text(format!(
                            "#{c:06X}: apply to the selected widget, or the screen background"
                        ));
                    if response.clicked() {
                        apply = Some(*c);
                    }
                    if saved {
                        response.context_menu(|ui| {
                            if ui.button("Remove swatch").clicked() {
                                remove = Some(i);
                            }
                        });
                    }
                }
            });
        }
        if let Some(c) = apply {
            self.apply_color(c);
        }
        if let Some(i) = remove {
            self.library.colors.remove(i);
            self.save_library();
        }
    }
    fn fonts(&mut self, ui: &mut Ui) {
        theme::section(ui, "Fonts", Some("Montserrat, built in".into()));
        for size in [16u8, 24, 32] {
            let users = self
                .project
                .views
                .iter()
                .flat_map(|v| &v.widgets)
                .filter(|w| {
                    matches!(w.kind, WidgetKind::Label | WidgetKind::Value) && w.font_size == size
                })
                .count();
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(40., 30.), Sense::hover());
                ui.painter().rect_filled(rect, 5., theme::CARD);
                ui.painter().text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    "Aa",
                    FontId::proportional(size as f32 * 0.6),
                    theme::TEXT,
                );
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.;
                    ui.label(RichText::new(format!("{size} px")).color(theme::TEXT));
                    ui.label(
                        RichText::new(match users {
                            0 => "Unused".to_owned(),
                            1 => "1 text widget".to_owned(),
                            n => format!("{n} text widgets"),
                        })
                        .small()
                        .color(if users == 0 {
                            theme::MUTED
                        } else {
                            theme::TEXT_2
                        }),
                    );
                });
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn components_insert_with_fresh_ids_and_respect_the_limit() {
        let mut e = Editor::default();
        let gauge = builtins().remove(0);
        assert!(e.insert_component(&gauge));
        let ids: Vec<u16> = e.widgets().iter().map(|w| w.id).collect();
        assert_eq!(ids, vec![1, 2, 3, 4, 5, 6]);
        assert_eq!(e.selected, Some(5));
        while e.widgets().len() + gauge.widgets.len() <= MAX_WIDGETS {
            assert!(e.insert_component(&gauge));
        }
        let before = e.widgets().len();
        assert!(!e.insert_component(&gauge));
        assert_eq!(e.widgets().len(), before);
        e.project.validate().unwrap();
        for c in builtins() {
            let mut e = Editor::default();
            assert!(e.insert_component(&c), "{}", c.name);
            e.project.validate().unwrap();
        }
    }
    #[test]
    fn saving_and_applying_assets() {
        let mut e = Editor {
            selected: Some(1),
            ..Default::default()
        };
        e.save_component(false);
        e.save_component(true);
        assert_eq!(e.library.components[0].widgets.len(), 1);
        assert_eq!(e.library.components[1].widgets.len(), 3);
        assert_eq!(e.library.components[1].name, "Free spin");
        e.apply_color(0x123456);
        assert_eq!(e.widgets()[1].color, 0x123456);
        e.selected = None;
        e.apply_color(0x654321);
        assert_eq!(e.project.views[0].background, 0x654321);
        let colors = project_colors(&e.project);
        assert!(colors.contains(&0x123456) && colors.contains(&0x654321));
        let mut sorted = colors.clone();
        sorted.dedup();
        assert_eq!(sorted.len(), colors.len());
    }
}
