//! Session actions (a labelled undo history you can jump through) and
//! named checkpoints that persist in the browser.
use super::{Editor, layers::widget_name};
use crate::icons::{self, Icon};
use crate::theme;
use egui::{Rect, RichText, Sense, Ui, Vec2, pos2};
use serde::{Deserialize, Serialize};
use view_model::{Project, View};

/// Edits closer together than this, with the same description, become
/// one action (slider drags, typing).
const MERGE_SECONDS: f64 = 1.0;
const MAX_ACTIONS: usize = 100;
const MAX_CHECKPOINTS: usize = 20;
#[cfg(target_arch = "wasm32")]
const CHECKPOINT_KEY: &str = "smartknob.checkpoints.v1";

/// A project state and the action that followed it (on the undo stack) or
/// led to it (on the redo stack).
#[derive(Clone, Debug)]
pub(super) struct Entry {
    pub project: Project,
    pub label: String,
    /// Session time (seconds) of the action's latest edit.
    pub at: f64,
}

/// A named snapshot saved in browser storage.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Checkpoint {
    pub name: String,
    /// Wall-clock time, milliseconds since the Unix epoch.
    pub saved: f64,
    pub project: Project,
}

fn quoted(s: &str) -> String {
    format!("“{s}”")
}

/// What changed in one view, if anything.
fn describe_view(old: &View, new: &View) -> Option<String> {
    let screen = quoted(&new.name);
    if old.name != new.name {
        return Some(format!("Renamed screen to {screen}"));
    }
    if new.widgets.len() > old.widgets.len() {
        let added = new
            .widgets
            .iter()
            .find(|w| old.widgets.iter().all(|o| o.id != w.id))?;
        return Some(format!("Added {}", widget_name(added)));
    }
    if new.widgets.len() < old.widgets.len() {
        let gone = old
            .widgets
            .iter()
            .find(|w| new.widgets.iter().all(|n| n.id != w.id))?;
        return Some(format!("Deleted {}", widget_name(gone)));
    }
    if old
        .widgets
        .iter()
        .map(|w| w.id)
        .ne(new.widgets.iter().map(|w| w.id))
    {
        return Some(format!("Reordered layers on {screen}"));
    }
    for (o, n) in old.widgets.iter().zip(&new.widgets) {
        let name = format!("{} {}", n.kind.label(), n.id);
        if (o.w, o.h) != (n.w, n.h) {
            return Some(format!("Resized {name}"));
        }
        if (o.x, o.y) != (n.x, n.y) {
            return Some(format!("Moved {name}"));
        }
        if o.color != n.color {
            return Some(format!("Recolored {name}"));
        }
        if o.text != n.text {
            return Some(format!("Edited text of {name}"));
        }
        if o.font_size != n.font_size {
            return Some(format!("Set {name} to {} px", n.font_size));
        }
    }
    if old.haptics != new.haptics {
        return Some(format!("Changed motor feedback on {screen}"));
    }
    if old.leds != new.leds {
        return Some(format!("Changed LED ring on {screen}"));
    }
    if old.background != new.background {
        return Some(format!("Changed background of {screen}"));
    }
    if (old.on_press, old.on_long_press) != (new.on_press, new.on_long_press) {
        return Some(format!("Changed events on {screen}"));
    }
    None
}

/// Human description of the change from `old` to `new`.
pub(super) fn describe(old: &Project, new: &Project) -> String {
    let ids = |p: &Project| p.views.iter().map(|v| v.id).collect::<Vec<_>>();
    if new.views.len() > old.views.len()
        && let Some(v) = new.views.iter().find(|v| !ids(old).contains(&v.id))
    {
        return format!("Added screen {}", quoted(&v.name));
    }
    if new.views.len() < old.views.len()
        && let Some(v) = old.views.iter().find(|v| !ids(new).contains(&v.id))
    {
        return format!("Deleted screen {}", quoted(&v.name));
    }
    if ids(old) != ids(new) {
        let mut a = ids(old);
        let mut b = ids(new);
        a.sort_unstable();
        b.sort_unstable();
        return if a == b {
            "Reordered screens".into()
        } else {
            "Replaced the project".into()
        };
    }
    if old.start_view != new.start_view
        && let Some(v) = new.views.iter().find(|v| v.id == new.start_view)
    {
        return format!("Set start screen to {}", quoted(&v.name));
    }
    old.views
        .iter()
        .zip(&new.views)
        .find_map(|(o, n)| describe_view(o, n))
        .unwrap_or_else(|| "Edited the project".into())
}

/// "just now", "42 s ago", "5 min ago"…
fn ago(seconds: f64) -> String {
    match seconds {
        s if s < 5. => "just now".into(),
        s if s < 60. => format!("{s:.0} s ago"),
        s if s < 3600. => format!("{:.0} min ago", (s / 60.).floor()),
        s => format!("{:.0} h ago", (s / 3600.).floor()),
    }
}

fn now_ms() -> f64 {
    #[cfg(target_arch = "wasm32")]
    return js_sys::Date::now();
    #[cfg(not(target_arch = "wasm32"))]
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0., |d| d.as_millis() as f64)
}

/// Local date and time of a checkpoint.
fn when(ms: f64) -> String {
    #[cfg(target_arch = "wasm32")]
    {
        let d = js_sys::Date::new(&ms.into());
        let months = [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ];
        format!(
            "{} {}, {:02}:{:02}",
            months[d.get_month() as usize % 12],
            d.get_date(),
            d.get_hours(),
            d.get_minutes()
        )
    }
    #[cfg(not(target_arch = "wasm32"))]
    format!("{:.0} s since 1970", ms / 1000.)
}

impl Editor {
    /// Record `old` as the state before the latest action. With `merge`,
    /// a quick repeat of the same action extends it instead.
    pub(super) fn record(&mut self, old: Project, merge: bool) {
        if old == self.project {
            return;
        }
        let label = describe(&old, &self.project);
        self.redo.clear();
        if merge
            && let Some(top) = self.undo.last_mut()
            && top.label == label
            && self.now - top.at < MERGE_SECONDS
        {
            top.at = self.now;
            return;
        }
        if self.undo.len() >= MAX_ACTIONS {
            self.undo.remove(0);
        }
        self.undo.push(Entry {
            project: old,
            label,
            at: self.now,
        });
    }
    pub(super) fn undo(&mut self) -> bool {
        let Some(e) = self.undo.pop() else {
            return false;
        };
        let after = std::mem::replace(&mut self.project, e.project);
        self.redo.push(Entry {
            project: after,
            ..e
        });
        self.reset_selection();
        true
    }
    pub(super) fn redo(&mut self) -> bool {
        let Some(e) = self.redo.pop() else {
            return false;
        };
        let before = std::mem::replace(&mut self.project, e.project);
        self.undo.push(Entry {
            project: before,
            ..e
        });
        self.reset_selection();
        true
    }
    /// Saved checkpoints, read from browser storage once.
    pub(super) fn load_checkpoints(&mut self) {
        #[cfg(target_arch = "wasm32")]
        if let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok().flatten())
            && let Ok(Some(json)) = storage.get_item(CHECKPOINT_KEY)
            && let Ok(list) = serde_json::from_str::<Vec<Checkpoint>>(&json)
        {
            self.checkpoints = list
                .into_iter()
                .filter(|c| c.project.validate().is_ok())
                .collect();
        }
    }
    fn save_checkpoints(&self) {
        #[cfg(target_arch = "wasm32")]
        if let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok().flatten())
            && let Ok(json) = serde_json::to_string(&self.checkpoints)
        {
            let _ = storage.set_item(CHECKPOINT_KEY, &json);
        }
    }
    pub(super) fn add_checkpoint(&mut self, name: &str) {
        let name = match name.trim() {
            "" => format!("Checkpoint {}", self.checkpoints.len() + 1),
            n => n.to_owned(),
        };
        if self.checkpoints.len() >= MAX_CHECKPOINTS {
            self.checkpoints.remove(0);
        }
        self.checkpoints.push(Checkpoint {
            name,
            saved: now_ms(),
            project: self.project.clone(),
        });
        self.save_checkpoints();
    }
    /// Replace the project with a checkpoint, as one undoable action.
    pub(super) fn restore_checkpoint(&mut self, i: usize) {
        let c = self.checkpoints[i].clone();
        let old = std::mem::replace(&mut self.project, c.project);
        self.reset_selection();
        if old != self.project {
            self.redo.clear();
            self.undo.push(Entry {
                project: old,
                label: format!("Restored checkpoint {}", quoted(&c.name)),
                at: self.now,
            });
            self.committed = true;
        }
    }
    /// Panel replacing the inspector while history is open.
    pub(super) fn history_panel(&mut self, ui: &mut Ui) {
        egui::Frame::new()
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("HISTORY")
                            .font(theme::bold(10.5))
                            .extra_letter_spacing(0.6)
                            .color(theme::TEXT),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icons::button(ui, Icon::Close, false, true, "Close history").clicked() {
                            self.show_history = false;
                        }
                    });
                });
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        self.checkpoint_list(ui);
                        theme::divider(ui);
                        self.action_list(ui);
                    });
            });
    }
    fn checkpoint_list(&mut self, ui: &mut Ui) {
        theme::section(
            ui,
            "Checkpoints",
            Some(format!("{}/{MAX_CHECKPOINTS}", self.checkpoints.len())),
        );
        ui.horizontal(|ui| {
            let save = ui.available_width() - 64.;
            ui.add(
                egui::TextEdit::singleline(&mut self.checkpoint_name)
                    .hint_text("Checkpoint name")
                    .char_limit(40)
                    .desired_width(save),
            );
            if theme::primary(ui, "Save").clicked() {
                let name = std::mem::take(&mut self.checkpoint_name);
                self.add_checkpoint(&name);
            }
        });
        if self.checkpoints.is_empty() {
            ui.label(
                RichText::new("Save a checkpoint before bigger changes; restore it any time. Checkpoints stay in this browser.")
                    .small()
                    .color(theme::MUTED),
            );
        }
        let mut restore = None;
        let mut delete = None;
        for (i, c) in self.checkpoints.iter().enumerate().rev() {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.;
                    ui.label(RichText::new(&c.name).color(theme::TEXT));
                    ui.label(
                        RichText::new(format!(
                            "{} · {} screens",
                            when(c.saved),
                            c.project.views.len()
                        ))
                        .small()
                        .color(theme::MUTED),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icons::button(ui, Icon::Close, false, true, "Delete checkpoint").clicked() {
                        delete = Some(i);
                    }
                    if ui.button("Restore").clicked() {
                        restore = Some(i);
                    }
                });
            });
        }
        if let Some(i) = restore {
            self.restore_checkpoint(i);
        }
        if let Some(i) = delete {
            self.checkpoints.remove(i);
            self.save_checkpoints();
        }
    }
    fn action_list(&mut self, ui: &mut Ui) {
        theme::section(ui, "Session actions", Some(format!("{}", self.undo.len())));
        ui.spacing_mut().item_spacing.y = 1.;
        let mut jump: Option<(bool, usize)> = None;
        // Undone actions (redo stack), newest first, dimmed.
        for k in 0..self.redo.len() {
            let e = &self.redo[k];
            if action_row(ui, &e.label, &ago(self.now - e.at), false, true).clicked() {
                // Redo everything up to and including this action.
                jump = Some((true, self.redo.len() - k));
            }
        }
        let n = self.undo.len();
        for k in (0..n).rev() {
            let e = &self.undo[k];
            let current = k + 1 == n;
            if action_row(ui, &e.label, &ago(self.now - e.at), current, false).clicked() {
                // Undo the actions after this one.
                jump = Some((false, n - 1 - k));
            }
        }
        if action_row(ui, "Opened the project", "", n == 0, false).clicked() {
            jump = Some((false, n));
        }
        if let Some((forward, steps)) = jump {
            for _ in 0..steps {
                if forward {
                    self.redo();
                } else {
                    self.undo();
                }
            }
            self.committed = true;
        }
        ui.add_space(6.);
        ui.label(
            RichText::new("Click an action to return to the project as it was right after it. Session actions reset when the page reloads.")
                .small()
                .color(theme::MUTED),
        );
    }
}

/// One row in the actions list: a timeline dot, the label and its age.
fn action_row(ui: &mut Ui, label: &str, age: &str, current: bool, undone: bool) -> egui::Response {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.), Sense::click());
    let p = ui.painter();
    if current {
        p.rect_filled(rect, 6., theme::ACCENT.linear_multiply(0.14));
    } else if response.hovered() {
        p.rect_filled(rect, 6., theme::CARD);
    }
    let x = rect.left() + 12.;
    p.vline(x, rect.y_range(), egui::Stroke::new(1., theme::BORDER_HI));
    let dot = if current {
        theme::ACCENT
    } else if undone {
        theme::MUTED.linear_multiply(0.6)
    } else {
        theme::TEXT_2
    };
    p.circle_filled(pos2(x, rect.center().y), if current { 4. } else { 3. }, dot);
    let fg = if current {
        theme::ACCENT
    } else if undone {
        theme::MUTED
    } else {
        theme::TEXT
    };
    let age_galley = p.layout_no_wrap(
        age.to_owned(),
        egui::FontId::proportional(10.5),
        theme::MUTED,
    );
    let right = rect.right() - 8. - age_galley.size().x;
    p.galley(
        pos2(right, rect.center().y - age_galley.size().y / 2.),
        age_galley,
        theme::MUTED,
    );
    let text = p.layout_no_wrap(label.to_owned(), egui::FontId::proportional(12.), fg);
    p.with_clip_rect(Rect::from_min_max(rect.min, pos2(right - 6., rect.max.y)))
        .galley(
            pos2(x + 12., rect.center().y - text.size().y / 2.),
            text,
            fg,
        );
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(if undone {
            "Redo to here"
        } else {
            "Return to this point"
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use view_model::WidgetKind;
    #[test]
    fn describes_the_change() {
        let old = Project::default();
        let mut new = old.clone();
        new.views[0].widgets[2].x += 4;
        assert_eq!(describe(&old, &new), "Moved Value 3");
        new.views[0].widgets[2].w += 4;
        assert_eq!(describe(&old, &new), "Resized Value 3");
        let mut new = old.clone();
        new.views.remove(1);
        assert_eq!(describe(&old, &new), "Deleted screen “Fine detents”");
        let mut new = old.clone();
        new.views[2].haptics.strength = 0.2;
        assert_eq!(
            describe(&old, &new),
            "Changed motor feedback on “Coarse detents”"
        );
        let mut new = old.clone();
        new.views[0]
            .widgets
            .push(view_model::Widget::new(9, WidgetKind::Bar));
        assert_eq!(describe(&old, &new), "Added Bar 9");
        let mut new = old.clone();
        new.views.swap(0, 1);
        assert_eq!(describe(&old, &new), "Reordered screens");
    }
    #[test]
    fn merges_quick_repeats_and_jumps_back() {
        let mut e = Editor::default();
        let original = e.project.clone();
        for step in 0..5 {
            let old = e.project.clone();
            e.project.views[0].haptics.strength = 0.1 * step as f32 + 0.1;
            e.now = step as f64 * 0.2;
            e.record(old, true);
        }
        assert_eq!(e.undo.len(), 1, "a slider drag is one action");
        let old = e.project.clone();
        e.project.views[0].name = "Renamed".into();
        e.now = 5.;
        e.record(old, true);
        assert_eq!(e.undo.len(), 2);
        assert_eq!(e.undo[1].label, "Renamed screen to “Renamed”");
        assert!(e.undo() && e.undo());
        assert_eq!(e.project, original);
        assert_eq!(e.redo.len(), 2);
        assert!(e.redo());
        assert_eq!(e.project.views[0].name, "Free spin");
        assert_eq!(e.project.views[0].haptics.strength, 0.5);
    }
    #[test]
    fn checkpoints_restore_as_an_undoable_action() {
        let mut e = Editor::default();
        e.add_checkpoint("  ");
        e.add_checkpoint("Before cleanup");
        assert_eq!(e.checkpoints[0].name, "Checkpoint 1");
        e.project.views.truncate(1);
        e.restore_checkpoint(1);
        assert_eq!(e.project.views.len(), 6);
        assert_eq!(
            e.undo.last().unwrap().label,
            "Restored checkpoint “Before cleanup”"
        );
        assert!(e.undo());
        assert_eq!(e.project.views.len(), 1);
    }
}
