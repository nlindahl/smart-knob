use crate::icons::{self, Icon};
use crate::theme;
use egui::{Align, Color32, Layout, RichText, UiBuilder, Vec2, vec2};
use view_model::{MAX_VIEWS, MAX_WIDGETS, Project, View, Widget, WidgetKind};

mod assets;
mod canvas;
mod history;
mod inspector;
mod layers;
mod sim;

/// What a click on the design canvas does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tool {
    Select,
    Hand,
    Place(WidgetKind),
}

/// Inspector tabs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tab {
    Design,
    Events,
    Knob,
    Device,
}

/// Left sidebar tabs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    Layers,
    Assets,
}

/// A pointer gesture in progress on the canvas or simulator.
#[derive(Clone, Debug)]
enum Gesture {
    Move {
        index: usize,
        origin: Widget,
    },
    Resize {
        index: usize,
        handle: canvas::Handle,
        origin: Widget,
    },
    Pan,
    Rotate {
        last: f32,
    },
}

/// Screen-alignment targets for the selected widget.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Align6 {
    Left,
    CenterX,
    Right,
    Top,
    CenterY,
    Bottom,
}

pub struct Editor {
    pub project: Project,
    view: usize,
    selected: Option<usize>,
    undo: Vec<history::Entry>,
    redo: Vec<history::Entry>,
    angle_deg: f32,
    position: i32,
    sub: f32,
    voltage: f32,
    flash_until: u32,
    texture: Option<egui::TextureHandle>,
    last_bundle: Vec<u8>,
    ring: Vec<u8>,
    /// Cached torque curve: bundle and view it was computed for, then
    /// [from_deg, to_deg, samples…] from the firmware haptics.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    curve: (Vec<u8>, u16, Vec<f32>),
    message: String,
    message_at: f64,
    gesture: Option<Gesture>,
    detent_text: String,
    saved: String,
    tool: Tool,
    /// Interactive simulator instead of the design canvas.
    simulate: bool,
    tab: Tab,
    /// Canvas zoom in screen points per display pixel; 0 fits on next frame.
    zoom: f32,
    /// Offset of the display's centre from the canvas centre.
    pan: Vec2,
    clipboard: Option<Widget>,
    /// Smart guides shown while dragging: (vertical, display pixel).
    guides: Vec<(bool, f32)>,
    /// Project before the current canvas gesture, for a single undo step.
    press_snapshot: Option<Project>,
    /// A gesture just committed its own undo step this frame.
    committed: bool,
    /// Session time in seconds, for history timestamps.
    now: f64,
    /// The history panel replaces the inspector.
    show_history: bool,
    checkpoints: Vec<history::Checkpoint>,
    checkpoint_name: String,
    side: Side,
    library: assets::Library,
    /// Mirror edits to the connected device and follow its state.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    live: bool,
    /// Live sync is on and a device is connected (updated every frame).
    live_active: bool,
    /// Last view reported by the device, to follow only its own changes.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    device_view: u16,
    /// Last view the device was asked to show.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    synced_view: u16,
}
fn color(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}
fn next_id<T>(items: &[T], id: impl Fn(&T) -> u16) -> u16 {
    (1..=u16::MAX)
        .find(|n| items.iter().all(|i| id(i) != *n))
        .unwrap()
}
impl Default for Editor {
    fn default() -> Self {
        let project = Project::default();
        Self {
            saved: serde_json::to_string(&project).unwrap(),
            project,
            view: 0,
            selected: None,
            undo: vec![],
            redo: vec![],
            angle_deg: 0.,
            position: 0,
            sub: 0.,
            voltage: 0.,
            flash_until: 0,
            texture: None,
            last_bundle: vec![],
            ring: vec![],
            curve: (vec![], 0, vec![]),
            message: String::new(),
            message_at: 0.,
            gesture: None,
            detent_text: String::new(),
            tool: Tool::Select,
            simulate: false,
            tab: Tab::Design,
            zoom: 0.,
            pan: Vec2::ZERO,
            clipboard: None,
            guides: vec![],
            press_snapshot: None,
            committed: false,
            now: 0.,
            show_history: false,
            checkpoints: vec![],
            checkpoint_name: String::new(),
            side: Side::Layers,
            library: assets::Library::default(),
            live: true,
            live_active: false,
            device_view: 0,
            synced_view: 0,
        }
    }
}
impl Editor {
    pub fn new(ctx: &egui::Context) -> Self {
        theme::apply(ctx);
        let mut app = Self::default();
        #[cfg(target_arch = "wasm32")]
        if let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok().flatten())
            && let Ok(Some(json)) = storage.get_item("smartknob.project.v1")
            && let Ok(p) = serde_json::from_str::<Project>(&json)
            && p.validate().is_ok()
        {
            app.project = p;
            app.saved = json;
        }
        app.detent_text = detent_text(&app.project.views[0]);
        app.load_checkpoints();
        app.load_library();
        app
    }
    fn say(&mut self, ctx: &egui::Context, text: impl Into<String>) {
        self.message = text.into();
        self.message_at = ctx.input(|i| i.time);
    }
    fn reset_selection(&mut self) {
        self.view = self.view.min(self.project.views.len().saturating_sub(1));
        self.selected = None;
        self.gesture = None;
        self.angle_deg = 0.;
        self.last_bundle.clear();
        #[cfg(target_arch = "wasm32")]
        super::browser::reset();
        self.detent_text = detent_text(&self.project.views[self.view]);
    }
    fn select_view(&mut self, i: usize, ms: u32) {
        if i != self.view {
            self.view = i;
            self.reset_selection();
            if self.project.views[i].leds.mode_flash {
                self.flash_until = ms + 180;
            }
        }
    }
    fn navigate(&mut self, long: bool, ms: u32) {
        let view = &self.project.views[self.view];
        if view.leds.press_flash {
            self.flash_until = ms + 180;
        }
        #[cfg(target_arch = "wasm32")]
        if let Ok(b) = self.project.bundle() {
            super::browser::simulate(&b, view.id, self.angle_deg.to_radians(), true, long);
        }
        let next = if long {
            view.on_long_press
        } else {
            view.on_press
        };
        if let Some(i) = self.project.views.iter().position(|v| v.id == next) {
            self.view = i;
            self.reset_selection();
            if self.project.views[i].leds.mode_flash {
                self.flash_until = ms + 180;
            }
        }
    }
    fn widgets(&self) -> &Vec<Widget> {
        &self.project.views[self.view].widgets
    }
    fn widgets_mut(&mut self) -> &mut Vec<Widget> {
        &mut self.project.views[self.view].widgets
    }
    /// Add a widget, centred on `at` (display pixels) when given.
    fn add_widget(&mut self, mut w: Widget, at: Option<(f32, f32)>) -> bool {
        let ws = self.widgets_mut();
        if ws.len() >= MAX_WIDGETS {
            return false;
        }
        w.id = next_id(ws, |w| w.id);
        if let Some((x, y)) = at {
            w.x = (x - w.w as f32 / 2.).round() as i16;
            w.y = (y - w.h as f32 / 2.).round() as i16;
        }
        clamp_widget(&mut w);
        ws.push(w);
        self.selected = Some(ws.len() - 1);
        true
    }
    fn place(&mut self, kind: WidgetKind, at: Option<(f32, f32)>) -> bool {
        self.add_widget(default_widget(kind), at)
    }
    fn duplicate_widget(&mut self, i: usize) -> bool {
        let mut w = self.widgets()[i].clone();
        w.x += 8;
        w.y += 8;
        self.add_widget(w, None)
    }
    fn delete_widget(&mut self, i: usize) {
        self.widgets_mut().remove(i);
        self.selected = None;
        self.gesture = None;
    }
    /// Move a widget one step towards the front or the back of the stack.
    fn restack(&mut self, i: usize, forward: bool) {
        let n = self.widgets().len();
        let j = if forward { i + 1 } else { i.wrapping_sub(1) };
        if j < n {
            self.widgets_mut().swap(i, j);
            self.selected = Some(j);
        }
    }
    fn align(&mut self, i: usize, to: Align6) {
        let w = &mut self.widgets_mut()[i];
        let (ww, wh) = (w.w as i16, w.h as i16);
        match to {
            Align6::Left => w.x = 0,
            Align6::CenterX => w.x = (240 - ww) / 2,
            Align6::Right => w.x = 240 - ww,
            Align6::Top => w.y = 0,
            Align6::CenterY => w.y = (240 - wh) / 2,
            Align6::Bottom => w.y = 240 - wh,
        }
    }
    fn add_view(&mut self, template: Option<View>) -> bool {
        if self.project.views.len() >= MAX_VIEWS {
            return false;
        }
        let id = next_id(&self.project.views, |v| v.id);
        let mut v = template.unwrap_or_else(|| View::new(id, "New view"));
        v.id = id;
        self.project.views.push(v);
        self.view = self.project.views.len() - 1;
        self.reset_selection();
        true
    }
    fn delete_view(&mut self, i: usize) {
        if self.project.views.len() < 2 {
            return;
        }
        let id = self.project.views.remove(i).id;
        let first = self.project.views[0].id;
        if self.project.start_view == id {
            self.project.start_view = first;
        }
        for v in &mut self.project.views {
            if v.on_press == id {
                v.on_press = 0;
            }
            if v.on_long_press == id {
                v.on_long_press = 0;
            }
        }
        // Keep the same view selected, or the previous one if it was deleted.
        if self.view > i || (self.view == i && i > 0) {
            self.view -= 1;
        }
        self.reset_selection();
    }
    fn move_view(&mut self, i: usize, down: bool) {
        let j = if down { i + 1 } else { i.wrapping_sub(1) };
        if j < self.project.views.len() {
            self.project.views.swap(i, j);
            if self.view == i {
                self.view = j;
            } else if self.view == j {
                self.view = i;
            }
        }
    }
    /// Keyboard shortcuts, skipped while a text field has focus. Returns
    /// whether undo or redo ran.
    fn shortcuts(&mut self, ctx: &egui::Context, ms: u32) -> bool {
        use egui::{Key, Modifiers as M};
        let mut history = false;
        let key = |m: M, k: Key| ctx.input_mut(|i| i.consume_key(m, k));
        if key(M::COMMAND | M::SHIFT, Key::Z) || key(M::COMMAND, Key::Y) {
            history |= self.redo();
        }
        if key(M::COMMAND, Key::Z) {
            history |= self.undo();
        }
        if ctx.egui_wants_keyboard_input() {
            return history;
        }
        if self.simulate {
            if key(M::NONE, Key::Escape) || key(M::NONE, Key::P) {
                self.simulate = false;
            }
            let step = self.project.views[self.view].haptics.width_deg;
            if key(M::NONE, Key::ArrowRight) || key(M::NONE, Key::ArrowUp) {
                self.angle_deg += step;
            }
            if key(M::NONE, Key::ArrowLeft) || key(M::NONE, Key::ArrowDown) {
                self.angle_deg -= step;
            }
            if key(M::SHIFT, Key::Enter) {
                self.navigate(true, ms);
            }
            if key(M::NONE, Key::Enter) {
                self.navigate(false, ms);
            }
            return history;
        }
        if key(M::NONE, Key::P) {
            self.simulate = true;
            self.gesture = None;
        }
        for (k, tool) in [
            (Key::V, Tool::Select),
            (Key::H, Tool::Hand),
            (Key::T, Tool::Place(WidgetKind::Label)),
            (Key::N, Tool::Place(WidgetKind::Value)),
            (Key::A, Tool::Place(WidgetKind::Arc)),
            (Key::B, Tool::Place(WidgetKind::Bar)),
            (Key::R, Tool::Place(WidgetKind::Rect)),
            (Key::O, Tool::Place(WidgetKind::Circle)),
        ] {
            if key(M::NONE, k) {
                self.tool = tool;
            }
        }
        if key(M::NONE, Key::Escape) {
            self.selected = None;
            self.tool = Tool::Select;
        }
        if key(M::NONE, Key::Num0) || key(M::SHIFT, Key::Num1) {
            self.zoom = 0.;
        }
        if key(M::NONE, Key::Plus) || key(M::NONE, Key::Equals) || key(M::SHIFT, Key::Equals) {
            self.zoom_by(1.25);
        }
        if key(M::NONE, Key::Minus) {
            self.zoom_by(0.8);
        }
        if let Some(c) = self.clipboard.clone()
            && key(M::COMMAND, Key::V)
        {
            let mut c = c;
            c.x += 8;
            c.y += 8;
            if self.add_widget(c, None) {
                self.clipboard = self.selected.map(|i| self.widgets()[i].clone());
            } else {
                self.say(ctx, format!("Views support at most {MAX_WIDGETS} widgets"));
            }
        }
        let Some(i) = self.selected.filter(|&i| i < self.widgets().len()) else {
            return history;
        };
        if key(M::NONE, Key::Delete) || key(M::NONE, Key::Backspace) {
            self.delete_widget(i);
            return history;
        }
        if key(M::COMMAND, Key::C) {
            self.clipboard = Some(self.widgets()[i].clone());
            self.say(ctx, "Copied widget");
        }
        if key(M::COMMAND, Key::D) && !self.duplicate_widget(i) {
            self.say(ctx, format!("Views support at most {MAX_WIDGETS} widgets"));
        }
        if key(M::COMMAND, Key::CloseBracket) {
            self.restack(i, true);
        }
        if key(M::COMMAND, Key::OpenBracket) {
            self.restack(i, false);
        }
        let (mut dx, mut dy) = (0i16, 0i16);
        for (m, step) in [(M::SHIFT, 10), (M::NONE, 1)] {
            dx += step * (key(m, Key::ArrowRight) as i16 - key(m, Key::ArrowLeft) as i16);
            dy += step * (key(m, Key::ArrowDown) as i16 - key(m, Key::ArrowUp) as i16);
        }
        if (dx, dy) != (0, 0)
            && let Some(w) = self.selected.and_then(|i| self.widgets_mut().get_mut(i))
        {
            w.x += dx;
            w.y += dy;
            clamp_widget(w);
        }
        history
    }
    fn zoom_by(&mut self, factor: f32) {
        if self.zoom > 0. {
            let z = (self.zoom * factor).clamp(canvas::MIN_ZOOM, canvas::MAX_ZOOM);
            self.pan *= z / self.zoom;
            self.zoom = z;
        }
    }
    pub fn ui(&mut self, root: &mut egui::Ui) {
        let ctx = root.ctx().clone();
        self.now = ctx.input(|i| i.time);
        let ms = (self.now * 1000.) as u32;
        ctx.request_repaint_after(std::time::Duration::from_millis(33));
        #[cfg(target_arch = "wasm32")]
        {
            let json = super::browser::take_import();
            if !json.is_empty() {
                match serde_json::from_str::<Project>(&json)
                    .map_err(|e| e.to_string())
                    .and_then(|p| {
                        p.validate()?;
                        Ok(p)
                    }) {
                    Ok(p) => {
                        let old = std::mem::replace(&mut self.project, p);
                        self.record(old, false);
                        self.reset_selection();
                        self.say(&ctx, "Project imported");
                    }
                    Err(e) => self.say(&ctx, e),
                }
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            self.live_active = self.live && super::browser::connected();
            self.follow_device();
        }
        let before = self.project.clone();
        let mut history_action = self.shortcuts(&ctx, ms);
        egui::Panel::top("toolbar")
            .exact_size(46.)
            .resizable(false)
            .frame(egui::Frame::new().fill(theme::PANEL))
            .show(root, |ui| history_action |= self.toolbar(ui));
        egui::Panel::left("layers")
            .default_size(252.)
            .size_range(220.0..=360.)
            .resizable(true)
            .frame(egui::Frame::new().fill(theme::PANEL))
            .show(root, |ui| self.layers(ui, ms));
        egui::Panel::right("inspector")
            .exact_size(312.)
            .resizable(false)
            .frame(egui::Frame::new().fill(theme::PANEL))
            .show(root, |ui| {
                if self.show_history {
                    self.history_panel(ui);
                } else {
                    self.inspector(ui);
                }
            });
        if self.simulate {
            self.simulator(root, ms);
        } else {
            self.canvas(root, ms);
        }
        #[cfg(target_arch = "wasm32")]
        if self.live_active {
            // The bridge debounces, so edits upload once they settle.
            if let Ok(bundle) = self.project.bundle() {
                super::browser::live_sync(&bundle);
            }
            let id = self.project.views[self.view].id;
            if id != self.synced_view {
                super::browser::live_select(id);
                self.synced_view = id;
            }
        } else {
            self.synced_view = 0;
        }
        let committed = std::mem::take(&mut self.committed);
        if !history_action && !committed && self.gesture.is_none() {
            self.record(before, true);
        }
        if let Ok(json) = serde_json::to_string(&self.project)
            && json != self.saved
        {
            #[cfg(target_arch = "wasm32")]
            if let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok().flatten())
            {
                let _ = storage.set_item("smartknob.project.v1", &json);
            }
            self.saved = json;
        }
    }
    /// Top bar: project menu, drawing tools, history, simulator and zoom.
    fn toolbar(&mut self, ui: &mut egui::Ui) -> bool {
        let mut history = false;
        let full = ui.max_rect().shrink2(vec2(12., 0.));
        ui.scope_builder(
            UiBuilder::new()
                .max_rect(full)
                .layout(Layout::left_to_right(Align::Center)),
            |ui| {
                theme::logo(ui, 24.);
                ui.label(
                    RichText::new("SmartKnob Studio")
                        .font(theme::bold(13.))
                        .color(theme::TEXT),
                );
                let menu = icons::button(ui, Icon::Menu, false, true, "Project");
                egui::Popup::menu(&menu).width(210.).show(|ui| {
                    self.project_menu(ui);
                });
            },
        );
        // Drawing tools, centred like a design tool's main toolbar.
        let tools = [
            (Tool::Select, Icon::Select, "Select and move (V)"),
            (Tool::Hand, Icon::Hand, "Pan the canvas (H, or hold Space)"),
            (Tool::Place(WidgetKind::Label), Icon::Text, "Label (T)"),
            (Tool::Place(WidgetKind::Value), Icon::Value, "Value (N)"),
            (Tool::Place(WidgetKind::Arc), Icon::Arc, "Arc (A)"),
            (Tool::Place(WidgetKind::Bar), Icon::Bar, "Bar (B)"),
            (Tool::Place(WidgetKind::Rect), Icon::Rect, "Rectangle (R)"),
            (Tool::Place(WidgetKind::Circle), Icon::Circle, "Circle (O)"),
        ];
        let group =
            egui::Rect::from_center_size(full.center(), vec2(8. * 28. + 7. * 2. + 11. + 8., 34.));
        ui.painter().rect(
            group,
            8.,
            theme::BG,
            egui::Stroke::new(1., theme::BORDER),
            egui::StrokeKind::Inside,
        );
        ui.scope_builder(
            UiBuilder::new()
                .max_rect(group.shrink2(vec2(4., 0.)))
                .layout(Layout::left_to_right(Align::Center)),
            |ui| {
                ui.spacing_mut().item_spacing.x = 2.;
                for (n, (tool, icon, tip)) in tools.into_iter().enumerate() {
                    if n == 2 {
                        ui.add_space(3.);
                        let x = ui.cursor().left();
                        let y = ui.max_rect().center().y;
                        ui.painter().vline(
                            x,
                            (y - 9.)..=(y + 9.),
                            egui::Stroke::new(1., theme::BORDER_HI),
                        );
                        ui.add_space(4.);
                    }
                    let active = self.tool == tool && !self.simulate;
                    if icons::button(ui, icon, active, !self.simulate, tip).clicked() {
                        self.tool = tool;
                    }
                }
            },
        );
        ui.scope_builder(
            UiBuilder::new()
                .max_rect(full)
                .layout(Layout::right_to_left(Align::Center)),
            |ui| {
                ui.spacing_mut().item_spacing.x = 4.;
                let zoom = if self.simulate {
                    "Fit".to_owned()
                } else {
                    format!("{:.0}%", self.zoom * 100.)
                };
                let z = ui.add_enabled(
                    !self.simulate,
                    egui::Button::new(RichText::new(zoom).size(12.).color(theme::TEXT_2))
                        .frame(false)
                        .min_size(vec2(48., 28.)),
                );
                egui::Popup::menu(&z).width(170.).show(|ui| {
                    if ui.button("Zoom in  (+)").clicked() {
                        self.zoom_by(1.25);
                    }
                    if ui.button("Zoom out  (−)").clicked() {
                        self.zoom_by(0.8);
                    }
                    if ui.button("Zoom to fit  (0)").clicked() {
                        self.zoom = 0.;
                    }
                    ui.separator();
                    for z in [1., 2., 3., 4., 6.] {
                        if ui.button(format!("{:.0}%", z * 100.)).clicked() {
                            self.zoom = z;
                            self.pan = Vec2::ZERO;
                        }
                    }
                });
                let (text, tint) = if self.live_active {
                    ("Live", theme::GOOD)
                } else if self.connected() {
                    ("USB", theme::GOOD)
                } else {
                    ("Offline", theme::MUTED)
                };
                let chip = theme::pill(ui, text, tint);
                let chip = ui
                    .interact(chip.rect, ui.id().with("device_chip"), egui::Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text("Device connection and live sync");
                if chip.clicked() {
                    self.tab = Tab::Device;
                }
                ui.add_space(6.);
                let play = if self.simulate {
                    theme::primary(ui, "■  Stop")
                } else {
                    theme::primary(ui, "▶  Simulate")
                };
                if play
                    .on_hover_text("Run the view in the simulator (P)")
                    .clicked()
                {
                    self.simulate = !self.simulate;
                    self.gesture = None;
                }
                ui.add_space(6.);
                let redo = icons::button(
                    ui,
                    Icon::Redo,
                    false,
                    !self.redo.is_empty(),
                    "Redo (Ctrl+Shift+Z)",
                );
                if redo.clicked() {
                    history |= self.redo();
                }
                let undo = icons::button(
                    ui,
                    Icon::Undo,
                    false,
                    !self.undo.is_empty(),
                    "Undo (Ctrl+Z)",
                );
                if undo.clicked() {
                    history |= self.undo();
                }
                let open = self.show_history;
                if icons::button(ui, Icon::History, open, true, "History and checkpoints").clicked()
                {
                    self.show_history = !open;
                }
            },
        );
        history
    }
    fn project_menu(&mut self, ui: &mut egui::Ui) {
        if ui.button("New project").clicked() {
            self.project = Project::default();
            self.reset_selection();
        }
        ui.separator();
        if ui.button("Import JSON…").clicked() {
            #[cfg(target_arch = "wasm32")]
            super::browser::import_project();
        }
        if ui.button("Export JSON").clicked() {
            #[cfg(target_arch = "wasm32")]
            super::browser::download(
                "smartknob.json",
                serde_json::to_string_pretty(&self.project)
                    .unwrap()
                    .as_bytes(),
                "application/json",
            );
        }
        if ui.button("Export bundle (.skv)").clicked() {
            match self.project.bundle() {
                Ok(_b) => {
                    #[cfg(target_arch = "wasm32")]
                    super::browser::download("smartknob.skv", &_b, "application/octet-stream");
                    self.say(ui.ctx(), "Bundle exported");
                }
                Err(e) => self.say(ui.ctx(), e),
            }
        }
        let code = ui.button("Export LVGL C code (.c)").on_hover_text(
            "Standalone LVGL 9 source for every screen, for use outside this firmware",
        );
        if code.clicked() {
            match self.project.lvgl_c() {
                Ok(_c) => {
                    #[cfg(target_arch = "wasm32")]
                    super::browser::download("smartknob_ui.c", _c.as_bytes(), "text/x-csrc");
                    self.say(ui.ctx(), "LVGL C code exported");
                }
                Err(e) => self.say(ui.ctx(), e),
            }
        }
        ui.separator();
        ui.label(
            RichText::new("Saved automatically in this browser. Export a file for backup.")
                .small()
                .color(theme::MUTED),
        );
    }
    fn connected(&self) -> bool {
        #[cfg(target_arch = "wasm32")]
        return super::browser::connected();
        #[cfg(not(target_arch = "wasm32"))]
        false
    }
}
/// A widget of `kind` with sensible starting geometry.
fn default_widget(kind: WidgetKind) -> Widget {
    let mut w = Widget::new(1, kind);
    match kind {
        WidgetKind::Circle => (w.w, w.h) = (40, 40),
        WidgetKind::Arc => (w.w, w.h) = (200, 200),
        WidgetKind::Bar => (w.w, w.h) = (160, 12),
        WidgetKind::Rect => (w.w, w.h) = (80, 60),
        _ => (),
    }
    w
}
/// Keep a widget inside the 240 × 240 display.
fn clamp_widget(w: &mut Widget) {
    w.w = w.w.clamp(1, 240);
    w.h = w.h.clamp(1, 240);
    if w.kind == WidgetKind::Circle {
        w.h = w.w;
    }
    w.x = w.x.clamp(0, (240 - w.w) as i16);
    w.y = w.y.clamp(0, (240 - w.h) as i16);
}
fn detent_text(v: &View) -> String {
    v.haptics
        .detents
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn editing_and_navigation() {
        let mut e = Editor::default();
        let before = e.project.clone();
        e.project.views[0].name = "Edited".into();
        e.record(before.clone(), false);
        assert_eq!(e.undo[0].project, before);
        assert_eq!(e.undo[0].label, "Renamed screen to “Edited”");
        e.navigate(false, 100);
        assert_eq!(e.view, 1);
        e.navigate(true, 200);
        assert_eq!(e.view, 0);
        e.project.validate().unwrap();
    }
    #[test]
    fn widget_operations_keep_the_project_valid() {
        let mut e = Editor::default();
        for kind in WidgetKind::ALL {
            assert!(e.place(kind, Some((235., 235.))));
        }
        let last = e.widgets().len() - 1;
        assert_eq!(e.selected, Some(last));
        assert!(e.duplicate_widget(last));
        e.align(0, Align6::Right);
        assert_eq!(e.widgets()[0].x as u16 + e.widgets()[0].w, 240);
        e.restack(0, true);
        assert_eq!(e.selected, Some(1));
        e.project.validate().unwrap();
        while e.widgets().len() < MAX_WIDGETS {
            assert!(e.place(WidgetKind::Rect, None));
        }
        assert!(!e.place(WidgetKind::Rect, None));
        e.delete_widget(0);
        assert_eq!(e.selected, None);
        e.project.validate().unwrap();
    }
    #[test]
    fn deleting_a_view_clears_navigation_to_it() {
        let mut e = Editor {
            view: 1,
            ..Default::default()
        };
        e.delete_view(1);
        assert!(e.project.views.iter().all(|v| v.on_press != 2));
        assert_eq!(e.view, 0);
        assert!(e.add_view(None));
        assert_eq!(e.view, e.project.views.len() - 1);
        e.move_view(e.view, false);
        assert_eq!(e.view, e.project.views.len() - 2);
        e.project.validate().unwrap();
    }
    #[test]
    fn ui_can_render_without_browser() {
        let ctx = egui::Context::default();
        let mut e = Editor::new(&ctx);
        for (simulate, history, side) in [(false, false, Side::Layers), (true, true, Side::Assets)]
        {
            e.simulate = simulate;
            e.show_history = history;
            e.side = side;
            for tab in [Tab::Design, Tab::Events, Tab::Knob, Tab::Device] {
                e.tab = tab;
                e.selected = Some(0);
                let mut output = ctx.run_ui(egui::RawInput::default(), |ui| e.ui(ui));
                output.textures_delta.clear();
            }
        }
        e.project.validate().unwrap();
    }
}
