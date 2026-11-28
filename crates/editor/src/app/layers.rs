//! Left sidebar: screens (views) as a layer tree with their widgets.
use super::{Editor, Side, Tab};
use crate::icons::{self, Icon};
use crate::theme;
use egui::{Color32, Pos2, Rect, Response, RichText, Sense, Ui, Vec2};
use view_model::{MAX_VIEWS, MAX_WIDGETS, Widget};

/// A tree edit applied after the rows are drawn.
type Action = Box<dyn FnOnce(&mut Editor)>;

/// Short name for a widget row, e.g. `Label “Free spin”`.
pub(super) fn widget_name(w: &Widget) -> String {
    if w.text.is_empty() {
        format!("{} {}", w.kind.label(), w.id)
    } else {
        format!("{} “{}”", w.kind.label(), w.text)
    }
}

/// One painted tree row. Returns the click response.
fn tree_row(
    ui: &mut Ui,
    indent: f32,
    icon: Icon,
    text: &str,
    selected: bool,
    current: bool,
    trailing: Option<(Icon, Color32)>,
) -> Response {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 28.), Sense::click());
    let p = ui.painter();
    if selected {
        p.rect_filled(rect, 6., theme::ACCENT.linear_multiply(0.14));
    } else if response.hovered() {
        p.rect_filled(rect, 6., theme::CARD);
    } else if current {
        p.rect_filled(rect, 6., theme::CARD.linear_multiply(0.6));
    }
    let fg = if selected {
        theme::ACCENT
    } else if current || response.hovered() {
        theme::TEXT
    } else {
        theme::TEXT_2
    };
    let x = rect.left() + indent;
    icons::paint(
        p,
        Rect::from_center_size(Pos2::new(x + 8., rect.center().y), Vec2::splat(14.)),
        icon,
        fg,
    );
    let right = rect.right() - if trailing.is_some() { 26. } else { 8. };
    let galley = p.layout(
        text.to_owned(),
        egui::FontId::proportional(12.5),
        fg,
        (right - x - 22.).max(10.),
    );
    let row = galley
        .rows
        .first()
        .map(|r| r.rect().height())
        .unwrap_or(14.);
    // Clip to one line so long text never wraps into the next row.
    p.with_clip_rect(Rect::from_min_max(rect.min, Pos2::new(right, rect.max.y)))
        .galley(Pos2::new(x + 22., rect.center().y - row / 2.), galley, fg);
    if let Some((icon, color)) = trailing {
        icons::paint(
            p,
            Rect::from_center_size(
                Pos2::new(rect.right() - 14., rect.center().y),
                Vec2::splat(12.),
            ),
            icon,
            color,
        );
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

impl Editor {
    pub(super) fn layers(&mut self, ui: &mut Ui, ms: u32) {
        egui::Frame::new()
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                theme::tabs(
                    ui,
                    &mut self.side,
                    &[(Side::Layers, "Layers"), (Side::Assets, "Assets")],
                );
                ui.add_space(6.);
                match self.side {
                    Side::Layers => self.layer_tree(ui, ms),
                    Side::Assets => self.assets(ui),
                }
            });
    }
    fn layer_tree(&mut self, ui: &mut Ui, ms: u32) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("SCREENS")
                    .font(theme::bold(10.5))
                    .extra_letter_spacing(0.6)
                    .color(theme::MUTED),
            );
            ui.label(
                RichText::new(format!("{}/{MAX_VIEWS}", self.project.views.len()))
                    .size(10.5)
                    .color(theme::MUTED),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 0.;
                let full = self.project.views.len() >= MAX_VIEWS;
                if icons::button(ui, Icon::Plus, false, !full, "Add a screen").clicked() {
                    self.add_view(None);
                }
                let dup = icons::button(ui, Icon::Duplicate, false, !full, "Duplicate screen");
                if dup.clicked() {
                    self.add_view(Some(self.project.views[self.view].clone()));
                }
            });
        });
        ui.add_space(2.);
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 1.;
                let mut action: Option<Action> = None;
                let count = self.project.views.len();
                for i in 0..count {
                    let v = &self.project.views[i];
                    let current = i == self.view;
                    let start = v.id == self.project.start_view;
                    let response = tree_row(
                        ui,
                        2.,
                        Icon::Screen,
                        &v.name,
                        current && self.selected.is_none(),
                        current,
                        start.then_some((Icon::Star, theme::WARN)),
                    )
                    .on_hover_text(if start {
                        "Start screen: shown after power-up"
                    } else {
                        "Screen"
                    });
                    if response.clicked() {
                        action = Some(Box::new(move |e: &mut Self| {
                            e.select_view(i, ms);
                            e.selected = None;
                            e.tab = Tab::Design;
                        }));
                    }
                    response.context_menu(|ui| {
                        if ui
                            .add_enabled(!start, egui::Button::new("Set as start screen"))
                            .clicked()
                        {
                            let id = self.project.views[i].id;
                            action = Some(Box::new(move |e: &mut Self| e.project.start_view = id));
                        }
                        if ui
                            .add_enabled(count < MAX_VIEWS, egui::Button::new("Duplicate"))
                            .clicked()
                        {
                            let v = self.project.views[i].clone();
                            action = Some(Box::new(move |e: &mut Self| {
                                e.add_view(Some(v));
                            }));
                        }
                        if ui
                            .add_enabled(i > 0, egui::Button::new("Move up"))
                            .clicked()
                        {
                            action = Some(Box::new(move |e: &mut Self| e.move_view(i, false)));
                        }
                        if ui
                            .add_enabled(i + 1 < count, egui::Button::new("Move down"))
                            .clicked()
                        {
                            action = Some(Box::new(move |e: &mut Self| e.move_view(i, true)));
                        }
                        ui.separator();
                        if ui
                            .add_enabled(
                                count > 1,
                                egui::Button::new(RichText::new("Delete").color(theme::DANGER)),
                            )
                            .clicked()
                        {
                            action = Some(Box::new(move |e: &mut Self| e.delete_view(i)));
                        }
                    });
                    if !current {
                        continue;
                    }
                    // Widgets front-most first, as in a design tool's layer list.
                    let n = self.widgets().len();
                    for j in (0..n).rev() {
                        let w = &self.widgets()[j];
                        let response = tree_row(
                            ui,
                            20.,
                            Icon::widget(w.kind),
                            &widget_name(w),
                            self.selected == Some(j),
                            false,
                            None,
                        );
                        if response.clicked() {
                            action = Some(Box::new(move |e: &mut Self| {
                                e.selected = Some(j);
                                e.tab = Tab::Design;
                            }));
                        }
                        response.context_menu(|ui| {
                            if ui
                                .add_enabled(j + 1 < n, egui::Button::new("Bring forward"))
                                .clicked()
                            {
                                action = Some(Box::new(move |e: &mut Self| e.restack(j, true)));
                            }
                            if ui
                                .add_enabled(j > 0, egui::Button::new("Send backward"))
                                .clicked()
                            {
                                action = Some(Box::new(move |e: &mut Self| e.restack(j, false)));
                            }
                            if ui
                                .add_enabled(n < MAX_WIDGETS, egui::Button::new("Duplicate"))
                                .clicked()
                            {
                                action = Some(Box::new(move |e: &mut Self| {
                                    e.duplicate_widget(j);
                                }));
                            }
                            if ui.button("Copy").clicked() {
                                let w = self.widgets()[j].clone();
                                action = Some(Box::new(move |e: &mut Self| e.clipboard = Some(w)));
                            }
                            ui.separator();
                            if ui
                                .button(RichText::new("Delete").color(theme::DANGER))
                                .clicked()
                            {
                                action = Some(Box::new(move |e: &mut Self| e.delete_widget(j)));
                            }
                        });
                    }
                    if n == 0 {
                        ui.horizontal(|ui| {
                            ui.add_space(42.);
                            ui.label(
                                RichText::new("No widgets: pick a tool above and click the canvas")
                                    .small()
                                    .color(theme::MUTED),
                            );
                        });
                    }
                    ui.add_space(2.);
                }
                ui.add_space(8.);
                ui.label(
                    RichText::new(format!(
                        "{}/{MAX_WIDGETS} widgets on this screen · right-click a layer for more",
                        self.widgets().len()
                    ))
                    .small()
                    .color(theme::MUTED),
                );
                if let Some(action) = action {
                    action(self);
                }
            });
    }
}
