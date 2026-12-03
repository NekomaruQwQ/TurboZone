use turbozone_core::*;

use crate::fonts;
use crate::fonts::*;

use std::time::Duration;
use std::time::Instant;

use tap::prelude::*;
use euclid::default::Size2D;
use smol_str::SmolStr;
use smol_str::format_smolstr;

use eframe::egui::*;
use eframe::egui::collapsing_header::CollapsingState;

/// Standard client-area sizes, ordered from largest to smallest.
pub const STANDARD_SIZE: &[(&str, &[[i32; 2]])] = &[
    ("16:10", &[
        [3840, 2400],
        [2880, 1800],
        [2560, 1600],
        [1920, 1200],
        [1680, 1050],
        [1440, 900],
        [1280, 800],
        [960, 600],
    ]),
    ("16:9", &[
        [3840, 2160],
        [2880, 1620],
        [2560, 1440],
        [1920, 1080],
        [1600, 900],
        [1360, 768],
        [1280, 720],
        [1024, 576],
        [960, 540],
    ]),
];

/// Initial viewport chosen to keep the M0 layout comfortable with current
/// metadata. Its width is also the only width: action rows are laid out for
/// it, so only the height follows the user.
pub const TURBOZONE_WINDOW_SIZE: [f32; 2] = [450.0, 720.0];

/// Vertical resize limits in logical pixels. The minimum keeps a few groups
/// visible. The maximum must stay finite because winit converts it to integer
/// pixels; it exceeds any common work-area height.
const TURBOZONE_WINDOW_HEIGHT_RANGE: [f32; 2] = [300.0, 4096.0];

/// Native state changes less often than the UI paints, so snapshots use a
/// separate cadence.
const UPDATE_INTERVAL: Duration = Duration::from_nanos(1_000_000_000 / 3);

// Icons come from the bundled Nerd Font; the cross is ordinary typography.
const ICON_CROSS: char = '\u{00d7}';

/// Formats a physical client size identically in window rows, resize buttons,
/// and the size menu, so one size always reads the same.
fn size_label(size: Size2D<i32>) -> String {
    format!("{}{ICON_CROSS}{}", size.width, size.height)
}

/// TurboZone application state shared by the logic and UI phases.
///
/// The application engine owns native state and queued effects. This layer
/// owns framework timing and turns one immutable snapshot into an ordered batch
/// of user-requested actions.
pub struct App<E: Engine<P>, P: Platform> {
    engine: E,
    /// Retry pacing belongs to presentation, including failed capture attempts.
    last_update_completed: Instant,
    window_diagnostics: Vec<WindowDiagnostic<P::Window>>,
}

/// Presentation text for one failed window, refreshed only after engine
/// updates. Native Display may query live metadata, so repainting must reuse
/// the captured text.
struct WindowDiagnostic<H> {
    handle: H,
    description: SmolStr,
    message: SmolStr,
}

impl<E: Engine<P>, P: Platform> eframe::App for App<E, P> {
    fn logic(&mut self, _: &Context, _: &mut eframe::Frame) {
        if self.should_update(Instant::now()) {
            self.update();
        }
    }

    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let mut actions = Vec::new();

        CentralPanel::default().show(ui, |ui| {
            use eframe::egui::style::ScrollStyle;
            use eframe::egui::scroll_area::ScrollBarVisibility;

            ui.style_mut().spacing.scroll = ScrollStyle::solid();

            ScrollArea::vertical()
                .auto_shrink(false)
                .scroll_bar_visibility(ScrollBarVisibility::AlwaysVisible)
                .show(ui, |ui| {
                    self.app_ui(
                        ui,
                        &mut |target, action| actions.push((target, action)));
                });
        });

        if !actions.is_empty() {
            ui.request_repaint();
        }

        self.engine.queue(actions);
    }
}

impl<E: 'static + Engine<P>, P: 'static + Platform> App<E, P> {
    pub fn into_dyn_app(self: Box<Self>) -> Box<dyn eframe::App> {
        self
    }
}

impl<E: Engine<P>, P: Platform> App<E, P> {
    /// Takes ownership of an application service and performs its initial
    /// update.
    pub fn new(engine: E) -> Self {
        let mut app = Self {
            engine,
            last_update_completed: Instant::now(),
            window_diagnostics: Vec::new(),
        };
        app.update();
        app
    }

    /// Starts at [`TURBOZONE_WINDOW_SIZE`] and resizes only vertically.
    /// Maximizing stays disabled because it would also widen the window.
    pub fn viewport() -> ViewportBuilder {
        let [width, _] = TURBOZONE_WINDOW_SIZE;
        let [min_height, max_height] = TURBOZONE_WINDOW_HEIGHT_RANGE;
        ViewportBuilder::default()
            .with_inner_size(TURBOZONE_WINDOW_SIZE)
            .with_min_inner_size([width, min_height])
            .with_max_inner_size([width, max_height])
            .with_resizable(true)
            .with_maximize_button(false)
    }

    /// Installs the UI's visuals, bundled fonts, and style on a fresh context.
    ///
    /// The fonts here are the whole stack: a later `Context::set_fonts` call
    /// would replace them and drop the icon glyphs this UI renders.
    pub fn setup_egui(egui: &Context) {
        egui.set_fonts(fonts::definitions());
        egui.set_visuals(Visuals::dark().tap_mut(Self::setup_visuals));
        egui.style_mut_of(Theme::Dark, Self::setup_style);
        egui.style_mut_of(Theme::Light, Self::setup_style);
    }

    fn setup_visuals(visuals: &mut Visuals) {
        const FIELDS: &[fn(&mut Visuals) -> &mut style::WidgetVisuals] = &[
            |visuals: &mut Visuals| &mut visuals.widgets.active,
            |visuals: &mut Visuals| &mut visuals.widgets.inactive,
            |visuals: &mut Visuals| &mut visuals.widgets.hovered,
            |visuals: &mut Visuals| &mut visuals.widgets.open,
        ];

        for field in FIELDS {
            field(visuals).corner_radius = CornerRadius::same(4);
        }
    }

    const fn setup_style(style: &mut Style) {
        style.interaction.selectable_labels = false;
    }

    /// Uses completion time for both successful captures and failed retry
    /// attempts. Pending actions bypass the cadence; no clock or timer policy
    /// enters the backend.
    fn should_update(&self, now: Instant) -> bool {
        self.engine.has_pending_actions() ||
        now.saturating_duration_since(self.last_update_completed)
            >= UPDATE_INTERVAL
    }

    /// Advances native observations and rebuilds their diagnostic presentation
    /// together. Diagnostic rows sort by captured description independently of
    /// backend order. Repainting reuses the text while widget identity
    /// continues to use native handles.
    fn update(&mut self) {
        self.engine.update();
        self.last_update_completed = Instant::now();
        self.window_diagnostics.clear();
        if let Ok(view) = self.engine.view() {
            self.window_diagnostics.extend(
                view.errors.into_iter().map(|(handle, error)| {
                    WindowDiagnostic {
                        handle,
                        description: format_smolstr!("{handle}"),
                        message: format_smolstr!("{error:#}"),
                    }
                }));
            self.window_diagnostics
                .sort_by(|a, b| a.description.cmp(&b.description));
        }
    }

    /// Derives a borrowed view for this paint and emits actions without native
    /// effects. Enumeration failure replaces all previous content; per-window
    /// failures coexist with usable groups. Both diagnostic states remain
    /// visible when logs are silent.
    fn app_ui<F: FnMut(P::Window, WindowAction)>(
        &self,
        ui: &mut Ui,
        action_callback: &mut F) {
        let view = match self.engine.view() {
            Ok(view) => view,
            Err(error) => {
                ui.colored_label(
                    ui.visuals().error_fg_color,
                    "Couldn't read windows");
                ui.add(
                    Label::new(format!("{error:#}"))
                        .wrap()
                        .selectable(true));
                ui.weak("Retrying automatically.");
                return;
            },
        };

        for group in &view.groups {
            let group_id = (
                group.rule_name.as_str(),
                group.program.path.as_str());
            ui.push_id(group_id, |ui| {
                Self::group_ui(ui, group, action_callback);
            });
        }

        if view.groups.is_empty() && view.errors.is_empty() {
            ui.weak("- nothing here -");
        }

        self.diagnostics_ui(ui, &view);
    }

    fn diagnostics_ui(
        &self,
        ui: &mut Ui,
        view: &EngineView<'_, <P as Platform>::Window>) {
        if !self.window_diagnostics.is_empty() {
            if !view.groups.is_empty() {
                ui.separator();
            }
            ui.colored_label(
                ui.visuals().warn_fg_color,
                format!(
                    "Windows with errors ({})",
                    self.window_diagnostics.len()));
            for diagnostic in &self.window_diagnostics {
                // Identity remains stable across title changes and
                // sorting/recovery.
                ui.push_id(("window-error", diagnostic.handle), |ui| {
                    ui.add(Label::new(diagnostic.description.as_str())
                        .wrap().selectable(true));
                    ui.add(
                        Label::new(
                            RichText::new(diagnostic.message.as_str()).weak())
                            .wrap()
                            .selectable(true));
                    ui.add_space(4.0);
                });
            }
        }
    }

    /// Renders engine-provided group controls and preserves the captured
    /// target order.
    ///
    /// The group's member rows sit behind a disclosure with two handles: the
    /// title block, and the arrow in the group action row's gutter. While the
    /// title is hovered, its text and the arrow both take the theme's hovered
    /// text color, which ties the arrow to its group without spending a line
    /// on a separate header or indenting the title.
    /// The arrow's gutter is the body's indent, so group and window actions
    /// start at the same offset. egui's `CollapsingHeader` lets only its own
    /// arrow toggle, so this composes `CollapsingState` directly.
    fn group_ui<F: FnMut(P::Window, WindowAction)>(
        ui: &mut Ui,
        group: &WindowGroup<'_, P::Window>,
        action_callback: &mut F) {
        let mut disclosure = CollapsingState::load_with_default_open(
            ui.ctx(),
            ui.make_persistent_id(0),
            false);

        // A sensed scope registers beneath its contents, so its labels stay
        // hovered and the truncated path keeps its full-text tooltip.
        let title = ui
            .scope_builder(UiBuilder::new().sense(Sense::click()), |ui| {
                // Every title label derives its color from the base text
                // color, weak ones at reduced opacity, so replacing it here
                // lightens the whole block and keeps its hierarchy. The
                // change stays in this scope's own copy of the style.
                if ui.response().hovered() {
                    let widgets = &mut ui.visuals_mut().widgets;
                    widgets.noninteractive.fg_stroke.color =
                        widgets.hovered.fg_stroke.color;
                }

                ui.horizontal(|ui| {
                    ui.heading(group.program.description.as_str());
                    ui.weak(format!("({})", group.windows.len()));
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(group.rule_name.as_str())
                            .monospace()
                            .weak());
                });

                ui.add(
                    Label::new(
                        RichText::new(group.program.path.as_str()).weak())
                            .truncate());
            })
            .response;
        if title.clicked() {
            disclosure.toggle(ui);
        }

        // Header and body run one after the other, so each closure can borrow
        // the action callback mutably in turn.
        let header = ui.horizontal(|ui| {
            // Like `CollapsingState::show_header`, the arrow alone fills the
            // indent gutter.
            ui.spacing_mut().item_spacing.x = 0.0;
            disclosure.show_toggle_button(ui, move |ui, openness, arrow| {
                if title.hovered() {
                    let lit = title.with_new_rect(arrow.rect);
                    collapsing_header::paint_default_icon(ui, openness, &lit);
                } else {
                    collapsing_header::paint_default_icon(ui, openness, arrow);
                }
            });
            Self::action_ui(ui, &group.actions, &mut |action| {
                for window in &group.windows {
                    action_callback(window.handle, action);
                }
            });
        });

        disclosure.show_body_indented(&header.response, ui, |ui| {
            for window in &group.windows {
                ui.push_id(window.handle, |ui| {
                    Self::window_ui(ui, window, &mut |action| {
                        action_callback(window.handle, action);
                    });
                });
            }
        });

        ui.add_space(8.0);
    }

    /// Observed metadata supplies row text; availability already contains
    /// control policy.
    fn window_ui<F: FnMut(WindowAction)>(
        ui: &mut Ui,
        window: &WindowView<'_, P::Window>,
        action_callback: &mut F) {
        ui.horizontal(|ui| {
            ui.style_mut().spacing.item_spacing.x = 4.0;
            ui.label(ICON_WINDOW.to_owned());
            match window.info.state {
                WindowState::Maximized => { ui.weak("[max]"); },
                WindowState::Minimized => { ui.weak("[min]"); },
                WindowState::Normal => {},
            }
            ui.add(Label::new(window.info.title.as_str()).truncate());
            ui.weak(size_label(window.info.content_rect.size))
        });

        ui.horizontal(|ui| {
            Self::action_ui(ui, &window.actions, action_callback);
        });
    }

    /// Maps explicit action states to widgets without interpreting authored
    /// rules.
    ///
    /// Every control keeps its natural height, `interact_size.y`, which is
    /// also the row's starting height. egui centers each widget on the row as
    /// it is when placed and grows rows only downward, so a widget taller
    /// than its slot would push itself and every later widget off the shared
    /// center line. Buttons therefore get a minimum width rather than an
    /// `add_sized` slot.
    fn action_ui<F: FnMut(WindowAction)>(
        ui: &mut Ui,
        actions: &WindowActionAvailability,
        action_callback: &mut F) {
        ui.style_mut().spacing.item_spacing.x = 4.0;

        if actions.center != WindowActionState::Disabled {
            ui.weak("POSITION");
            let icon = if actions.center == WindowActionState::Satisfied {
                ICON_CHECK_BOX
            } else {
                ICON_EMPTY_BOX
            };
            ui.add_enabled_ui(
                actions.center == WindowActionState::Enabled,
                |ui| {
                    Button::new("CENTER")
                        .left_text(icon)
                        .min_size(Vec2::new(80.0, 0.0))
                        .pipe(|button| ui.add(button))
                        .clicked()
                        .then(|| action_callback(WindowAction::Center));
                });
        } else {
            ui.weak("MOVE DISABLED");
        }

        // In a horizontal row this is a vertical line filling the row's
        // height, so it keeps the shared center line described above.
        ui.separator();

        match actions.resize {
            ResizeState::Disabled => { ui.weak("RESIZE DISABLED"); },
            ResizeState::Exact(target) => {
                ui.weak("SIZE");
                Self::resize_target_ui(ui, target, action_callback);
            },
            ResizeState::Selector { primary, ref settings } => {
                ui.weak("SIZE");
                if let Some(target) = primary {
                    Self::resize_target_ui(ui, target, action_callback);
                    ui.weak("OR");
                }
                let selected = ComboBox::from_id_salt("size")
                    .width(80.0)
                    .selected_text("SELECT")
                    .show_ui(ui, |ui| Self::size_select_ui(ui, None, settings))
                    .inner
                    .flatten();
                if let Some(size) = selected {
                    action_callback(WindowAction::Resize(size));
                }
            },
        }
    }

    /// Both exact and selector-primary buttons use the supplied satisfaction
    /// state.
    fn resize_target_ui<F: FnMut(WindowAction)>(
        ui: &mut Ui,
        target: ResizeTarget,
        action_callback: &mut F) {
        let icon =
            if target.satisfied { ICON_CHECK_BOX } else { ICON_EMPTY_BOX };
        ui.add_enabled_ui(!target.satisfied, |ui| {
            Button::new(size_label(target.size))
                .left_text(icon)
                .min_size(Vec2::new(80.0, 0.0))
                .pipe(|button| ui.add(button))
                .clicked()
                .then(|| action_callback(WindowAction::Resize(target.size)));
        });
    }

    /// Converts selector clicks into values; native work stays outside egui
    /// callbacks.
    fn size_select_ui(
        ui: &mut Ui,
        selected: Option<Size2D<i32>>,
        selector: &ResizeSelector) -> Option<Size2D<i32>> {
        let mut selected_size = None;
        let mut available = false;
        for &(name, resolutions) in STANDARD_SIZE {
            let mut heading_shown = false;
            for size in resolutions.iter().copied().map(Size2D::from)
                .filter(|&size| selector.allows_size(size)) {
                available = true;
                if !heading_shown {
                    ui.add_sized(
                        (ui.available_width(), 0.0),
                        Label::new(
                            RichText::new(format!("-{name}-  ")).weak()));
                    heading_shown = true;
                }
                if ui.selectable_label(selected == Some(size), size_label(size))
                    .clicked() {
                    selected_size = Some(size);
                    ui.close();
                }
            }
            if heading_shown {
                ui.label("");
            }
        }
        if !available {
            ui.weak("No sizes within configured limits");
        }
        selected_size
    }
}
