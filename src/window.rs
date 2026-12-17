//! Settings window with live preview.

use eframe::egui::{
    self, Align2, Button, Color32, ComboBox, CornerRadius, DragValue, FontId, Mesh, Pos2, Rect, RichText, Sense,
    Shape, Slider, Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};

use crate::display::{self, WIDTH, Color, HEIGHT, Layout, Animation, Part};
use crate::settings::{
    Effect, Settings, Profile, Direction, Page, Status, Transition, Metric, Zone, DIGITS, ZONES, now,
    read_profiles, save_profiles,
};
use crate::lang::tr;
use crate::presets;
use crate::update;

const BACKGROUND: Color32 = Color32::from_rgb(22, 25, 31);
const CARD: Color32 = Color32::from_rgb(31, 35, 43);
const BORDER: Color32 = Color32::from_rgb(52, 58, 70);
const TEXT: Color32 = Color32::from_rgb(226, 230, 237);
const MUTED: Color32 = Color32::from_rgb(150, 158, 172);
const ACCENT: Color32 = Color32::from_rgb(46, 196, 182);
const WARNING: Color32 = Color32::from_rgb(255, 176, 66);

const SWATCHES: [Color; 8] = [
    [255, 0, 0], [255, 90, 0], [255, 220, 0], [0, 255, 0],
    [0, 220, 255], [0, 60, 255], [220, 0, 255], [255, 255, 255],
];

/// `wgpu` draws through Direct3D 12 or Vulkan instead of OpenGL, for machines whose
/// OpenGL is missing or too old (virtual machines, remote desktop, broken drivers).
pub fn open(wgpu: bool) -> Result<(), String> {
    let options = eframe::NativeOptions {
        renderer: if wgpu { eframe::Renderer::Wgpu } else { eframe::Renderer::Glow },
        viewport: egui::ViewportBuilder::default()
            .with_title("RightSaidDisplay")
            .with_app_id("rightsaiddisplay")
            .with_drag_and_drop(false)
            .with_inner_size([1060.0, 720.0])
            .with_min_inner_size([960.0, 600.0]),
        ..Default::default()
    };
    eframe::run_native("RightSaidDisplay", options, Box::new(|cc| Ok(Box::new(Window::new(&cc.egui_ctx)))))
        .map_err(|e| e.to_string())
}

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Light,
    Display,
    Extras,
    Profile,
}

struct Window {
    e: Settings,
    saved: Settings,
    error: Option<String>,
    status: Option<Status>,
    next_status: f64,
    layout: Layout,
    animation: Animation,
    tab: Tab,
    zone: usize,
    profile: Result<Profile, String>,
    profile_name: String,
    confirm_reset: bool,
    #[cfg(windows)]
    updater: update::Updater,
    /// Installed with the installer, so it can update and uninstall itself
    #[cfg(windows)]
    installed: bool,
}

impl Window {
    fn new(ctx: &egui::Context) -> Self {
        ctx.set_theme(egui::Theme::Dark);
        ctx.all_styles_mut(|s| {
            s.spacing.item_spacing = vec2(8.0, 8.0);
            s.spacing.button_padding = vec2(12.0, 7.0);
            s.spacing.slider_width = 190.0;
            s.spacing.interact_size.y = 32.0; // center labels relative to buttons
            let v = &mut s.visuals;
            v.override_text_color = Some(TEXT);
            v.panel_fill = BACKGROUND;
            v.selection.bg_fill = ACCENT.gamma_multiply(0.55);
            v.selection.stroke = Stroke::new(1.0, TEXT);
            v.slider_trailing_fill = true;
            for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active] {
                w.corner_radius = CornerRadius::same(6);
            }
        });
        let (e, error) = match Settings::read() {
            Ok(e) => (e, None),
            Err(f) => (Settings::default(), Some(f)),
        };
        Self {
            saved: e.clone(),
            e,
            error,
            status: None,
            next_status: 0.0,
            layout: Layout::new(),
            animation: Animation::default(),
            tab: Tab::Light,
            zone: DIGITS,
            profile: read_profiles(),
            profile_name: String::new(),
            confirm_reset: false,
            #[cfg(windows)]
            updater: update::Updater::default(),
            #[cfg(windows)]
            installed: update::installed(),
        }
    }

    fn service_running(&self) -> bool {
        // After a change of the interval one report may still arrive at the old pace
        self.status.as_ref().is_some_and(|s| (now() - s.time).abs() < 5.0 + 2.0 * self.e.interval as f64)
    }

    /// The zone whose lighting is being edited
    fn active_zone(&self) -> usize {
        if self.e.uniform { DIGITS } else { self.zone }
    }

    fn preview(&mut self, ui: &mut Ui) {
        let width = ui.available_width();
        let factor = width / WIDTH;
        let (area, response) = ui.allocate_exact_size(vec2(width, HEIGHT * factor), Sense::click_and_drag());
        let p = ui.painter_at(area);
        p.rect(area, 10.0, Color32::from_rgb(8, 9, 12), Stroke::new(1.0, BORDER), StrokeKind::Inside);

        let position = |x: f32, y: f32| area.min + vec2(x, y) * factor;
        let empty = Status::default();
        let status = self.status.as_ref().filter(|_| self.service_running()).unwrap_or(&empty);
        let time = now();
        self.animation.advance(&self.e, status, time);
        let frame = display::render(&self.layout, &self.e, status, &self.animation, time);
        let h = display::brightness(&self.e) as f32;
        let bright = if h == 0.0 { 0.0 } else { (0.35 + 0.65 * h / 100.0).min(1.0) };

        for (i, (l, color)) in self.layout.chain.iter().zip(frame).enumerate() {
            let [r, g, b] = color.map(|k| ((k as f32 * bright) as u8).max(22));
            let f = Color32::from_rgb(r, g, b);
            let glyph = |text: &str, size: f32| {
                p.text(position(l.x, l.y), Align2::CENTER_CENTER, text, FontId::proportional(size * factor), f);
            };
            match l.part {
                Part::Cpu => glyph("CPU", 36.0),
                Part::Gpu => glyph("GPU", 36.0),
                Part::Celsius => glyph("°C", 32.0),
                Part::Fahrenheit => glyph("°F", 32.0),
                Part::Watt => glyph("W", 26.0),
                Part::Megahertz => glyph("MHz", 32.0),
                // Two LEDs behind one symbol: draw it once, centered
                Part::Percent if self.layout.chain[i - 1].part == Part::Percent => {
                    let (o, font) = (position(l.x - 6.0, l.y), FontId::proportional(30.0 * factor));
                    p.text(o, Align2::CENTER_CENTER, "%", font, f);
                }
                Part::Percent => {}
                Part::Digit { .. } | Part::Hundred => {
                    let r = Rect::from_center_size(position(l.x, l.y), vec2(l.b, l.h) * factor);
                    p.rect_filled(r, 3.0 * factor, f);
                }
                Part::Line => {
                    for dy in [-17.0, 17.0] {
                        let r = Rect::from_center_size(position(l.x, l.y + dy), vec2(l.b + 1.0, 5.0) * factor);
                        p.rect_filled(r, 0.0, f);
                    }
                }
                Part::TopBar | Part::Corner => {
                    // slanted stripes
                    let upright = l.part == Part::Corner && l.x > 740.0;
                    let (b, h) = (l.b / 2.0 - 3.0, l.h / 2.0);
                    let s = if upright { 0.0 } else { (h * 0.5).min(14.0) };
                    let t = if upright { 12.0 } else { 0.0 };
                    let points = vec![
                        position(l.x - b + s, l.y - h + t),
                        position(l.x + b + s, l.y - h - t),
                        position(l.x + b - s, l.y + h - t),
                        position(l.x - b - s, l.y + h + t),
                    ];
                    p.add(Shape::convex_polygon(points, f, Stroke::NONE));
                }
            }
        }

        // Paint if the zone under the pointer is set to tr("Painted"), otherwise select the zone
        let Some(pointer) = response.interact_pointer_pos().or(response.hover_pos()) else { return };
        let Some(i) = self.led_under(area, factor, pointer) else { return };
        let zone = self.layout.chain[i].part.zone();
        if self.e.zone(zone).effect == Effect::Painted {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
            let l = self.layout.chain[i];
            p.circle_stroke(position(l.x, l.y), 9.0, Stroke::new(1.5, Color32::WHITE));
            if response.clicked() || response.dragged() {
                self.e.painted[i] = self.e.zone(zone).color;
            }
        } else if response.clicked() && !self.e.uniform {
            self.zone = zone;
            self.tab = Tab::Light;
        }
    }

    /// Nearest LED to the pointer
    fn led_under(&self, area: Rect, factor: f32, pointer: Pos2) -> Option<usize> {
        let z = (pointer - area.min) / factor;
        let distance = |l: &display::Led| {
            let dx = ((l.x - z.x).abs() - l.b / 2.0).max(0.0);
            let dy = ((l.y - z.y).abs() - l.h / 2.0).max(0.0);
            (dx * dx + dy * dy, (l.x - z.x).powi(2) + (l.y - z.y).powi(2))
        };
        self.layout
            .chain
            .iter()
            .enumerate()
            .map(|(i, l)| (distance(l), i))
            .filter(|(d, _)| d.0 < 400.0)
            .min_by(|a, b| a.0.partial_cmp(&b.0).unwrap())
            .map(|(_, i)| i)
    }

    fn status_line(&self, ui: &mut Ui) {
        let (color, text) = match &self.status {
            _ if !self.service_running() => {
                (WARNING, tr("The service is not running. Please install it once (see README).").to_string())
            }
            Some(s) if s.connected => (ACCENT, tr("Display connected").to_string()),
            Some(s) => (WARNING, tr(&s.message).to_string()),
            None => return,
        };
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
            ui.painter().circle_filled(r.center(), 4.5, color);
            ui.add(egui::Label::new(text).wrap());
        });
        let warn = warning;
        if let Some(s) = self.status.as_ref().filter(|_| self.service_running()) {
            if !s.rivals.is_empty() {
                let text = format!("{} {}", tr("Another program drives the display as well, so it flickers. Please quit or uninstall it:"), s.rivals.join(", "));
                warn(ui, &text);
            }
            if !s.sensor_hint.is_empty() {
                warn(ui, tr(&s.sensor_hint));
            }
            if self.e.needs_gpu() && s.gpu.temperature.is_none() && s.gpu.load.is_none() {
                warn(ui, tr("No readings from the graphics card."));
            } else if self.e.needs_gpu() && !s.gpu_name.is_empty() {
                ui.label(RichText::new(&s.gpu_name).color(MUTED));
            }
        }
        if let Some(f) = &self.error {
            warn(ui, &format!("Settings: {f}"));
        }
    }

    /// Explains why the digits stay dark, with a button that fixes it
    fn dark_digits(&mut self, ui: &mut Ui) {
        if !self.e.on {
            return;
        }
        type Fix = fn(&mut Settings);
        let (text, button, fix): (&str, &str, Fix) = if self.e.pages.is_empty() {
            ("No page is selected, so the digits stay dark.", "Show processor", |e| e.pages = vec![Page::Cpu])
        } else if self.e.zone(DIGITS).effect == Effect::Off {
            ("The lighting of the digits is set to Off.", "Solid color", |e| e.zones[DIGITS].effect = Effect::Solid)
        } else if self.e.zone(DIGITS).brightness == 0 {
            ("The brightness of the digits is at 0 %.", "Set to 100 %", |e| e.zones[DIGITS].brightness = 100)
        } else if display::brightness(&self.e) == 0 {
            ("The brightness is at 0 %.", "Set to 65 %", |e| {
                e.brightness = e.brightness.max(65);
                e.night_brightness = e.night_brightness.max(65);
            })
        } else {
            return;
        };
        ui.add_space(4.0);
        ui.add(egui::Label::new(RichText::new(tr(text)).color(WARNING)).wrap());
        if ui.button(tr(button)).clicked() {
            fix(&mut self.e);
        }
    }

    fn light(&mut self, ui: &mut Ui) {
        card(ui, tr("Zone"), |ui| {
            ui.horizontal(|ui| {
                choice(ui, &mut self.e.uniform, true, tr("Whole display"), 110.0);
                for (i, name) in ZONES.into_iter().enumerate() {
                    let on = !self.e.uniform && self.zone == i;
                    if ui.add(Button::new(tr(name)).selected(on).min_size(vec2(80.0, 32.0))).clicked() {
                        if self.e.uniform {
                            // When splitting, continue with what is visible right now
                            for k in 1..4 {
                                self.e.zones[k] = self.e.zones[DIGITS].clone();
                            }
                            self.e.uniform = false;
                        }
                        self.zone = i;
                    }
                }
            });
        });

        let k = self.active_zone();
        card(ui, tr("Effect"), |ui| {
            for (name, list) in [("", Effect::LIGHTING), (tr("Driven by readings"), Effect::DRIVEN)] {
                if !name.is_empty() {
                    ui.add_space(2.0);
                    ui.label(RichText::new(name).color(MUTED));
                }
                ui.horizontal_wrapped(|ui| {
                    for (effect, name, help) in list {
                        let on = self.e.zones[k].effect == *effect;
                        let button = Button::new(tr(name)).selected(on).min_size(vec2(100.0, 30.0));
                        if ui.add(button).on_hover_text(tr(help)).clicked() {
                            self.e.zones[k].effect = *effect;
                        }
                    }
                });
            }
        });

        card(ui, tr("Fine tuning"), |ui| {
            let z = &mut self.e.zones[k];
            egui::Grid::new("tuning").num_columns(2).spacing([14.0, 8.0]).show(ui, |ui| {
                if z.effect.measures() {
                    ui.label(tr("Reading"));
                    ui.horizontal(|ui| {
                        let previous = z.metric;
                        metric_picker(ui, "zone_metric", &mut z.metric, true);
                        if z.metric != previous {
                            z.full_scale = z.metric.full_scale();
                        }
                        ui.label(tr("full at"));
                        ui.add(DragValue::new(&mut z.full_scale).range(1.0..=100_000.0).max_decimals(0));
                    });
                    ui.end_row();
                }
                if z.effect.directional() {
                    ui.label(tr("Direction"));
                    let name = Direction::ALL.iter().find(|r| r.0 == z.direction).map_or("", |r| r.1);
                    ComboBox::from_id_salt("direction").selected_text(tr(name)).width(210.0).show_ui(ui, |ui| {
                        for (r, name) in Direction::ALL {
                            ui.selectable_value(&mut z.direction, r, tr(name));
                        }
                    });
                    ui.end_row();
                }
                if z.effect.moves() {
                    ui.label(tr("Speed"));
                    ui.horizontal(|ui| {
                        ui.add(Slider::new(&mut z.speed, 0.1..=10.0).logarithmic(true).suffix("×"));
                        ui.checkbox(&mut z.speed_follows_load, tr("follows the CPU load"));
                    });
                    ui.end_row();
                }
                ui.label(tr("Brightness"));
                ui.add(Slider::new(&mut z.brightness, 0..=100).suffix(" %"));
                ui.end_row();
            });
            match z.effect {
                Effect::Painted => {
                    ui.label(RichText::new(tr("Pick a color, then paint in the preview on the left.")).color(MUTED));
                    if ui.button(tr("Fill the zone with this color")).clicked() {
                        let color = self.e.zones[k].color;
                        for (i, l) in self.layout.chain.iter().enumerate() {
                            if self.e.uniform || l.part.zone() == k {
                                self.e.painted[i] = color;
                            }
                        }
                    }
                }
                Effect::Duel => {
                    ui.label(RichText::new(tr("First color: CPU, second color: GPU")).color(MUTED));
                }
                _ => {}
            }
            if ui.button(tr("Reset this zone")).clicked() {
                self.e.zones[k] = Zone::default();
            }
        });

        let colors = self.e.zones[k].effect.colors();
        if colors >= 1 {
            let title = if colors == 2 { tr("First color") } else { tr("Color") };
            card(ui, title, |ui| color_picker(ui, &mut self.e.zones[k].color));
        }
        if colors == 2 {
            card(ui, tr("Second color"), |ui| color_picker(ui, &mut self.e.zones[k].color2));
        }
        if self.e.zones[k].effect.uses_stages() {
            self.stages(ui);
        }
    }

    fn stages(&mut self, ui: &mut Ui) {
        card(ui, tr("Color stages"), |ui| {
            ui.horizontal_wrapped(|ui| {
                for i in 0..5 {
                    ui.color_edit_button_srgb(&mut self.e.stage_colors[i]);
                    if i < 4 {
                        ui.label(tr("up to"));
                        let bottom = if i == 0 { 0.0 } else { self.e.stage_limits[i - 1] };
                        let top = if i == 3 { 200.0 } else { self.e.stage_limits[i + 1] };
                        let field = DragValue::new(&mut self.e.stage_limits[i]).range(bottom..=top);
                        ui.add(field.max_decimals(0));
                    } else {
                        ui.label(tr("above"));
                    }
                }
            });
            ui.checkbox(&mut self.e.stage_smooth, tr("Blend smoothly"));
            ui.label(RichText::new(tr("Temperatures in °C, everything else in percent.")).color(MUTED));
        });
    }

    fn display(&mut self, ui: &mut Ui) {
        card(ui, tr("Pages"), |ui| {
            egui::Grid::new("pages").num_columns(2).spacing([24.0, 8.0]).show(ui, |ui| {
                for (n, (page, name, help)) in Page::ALL.into_iter().enumerate() {
                    let mut on = self.e.pages.contains(&page);
                    if ui.checkbox(&mut on, tr(name)).on_hover_text(tr(help)).changed() {
                        self.e.pages.retain(|s| *s != page);
                        if on {
                            self.e.pages.push(page);
                            let rank = |s: &Page| Page::ALL.iter().position(|a| a.0 == *s);
                            self.e.pages.sort_by_key(rank);
                        }
                    }
                    if n % 2 == 1 {
                        ui.end_row();
                    }
                }
            });
            if self.e.pages.is_empty() {
                ui.label(RichText::new(tr("No page selected: the digits stay dark, only the lighting runs.")).color(MUTED));
            }
            if self.e.pages.len() > 1 {
                ui.horizontal(|ui| {
                    ui.label(tr("Switch every"));
                    ui.add(DragValue::new(&mut self.e.page_seconds).range(1..=3600).suffix(" s"));
                    ui.add_space(10.0);
                    for (u, name) in
                        [(Transition::Cut, tr("Cut")), (Transition::Fade, tr("Fade")), (Transition::Wipe, tr("Wipe"))]
                    {
                        choice(ui, &mut self.e.transition, u, tr(name), 70.0);
                    }
                });
                ui.checkbox(&mut self.e.title, tr("Show short names when switching (SSD, NET)"));
            }
        });
        if self.e.pages.contains(&Page::Custom) {
            card(ui, tr("Custom page"), |ui| {
                egui::Grid::new("custom").num_columns(4).spacing([12.0, 8.0]).show(ui, |ui| {
                    for (i, name) in [tr("Top left"), tr("Top right"), tr("Bottom left"), tr("Bottom right")].into_iter().enumerate()
                    {
                        ui.label(name);
                        metric_picker(ui, name, &mut self.e.custom[i], false);
                        if i == 1 {
                            ui.end_row();
                        }
                    }
                });
            });
        }
        if self.e.pages.contains(&Page::Text) || self.e.custom.contains(&Metric::Text) {
            card(ui, tr("Custom text"), |ui| {
                let field = egui::TextEdit::singleline(&mut self.e.text).char_limit(60).desired_width(320.0);
                ui.add(field);
                let hint = tr("Scrolls from five characters on. Some letters (K, M, W, X) can only be approximated.");
                ui.label(RichText::new(hint).color(MUTED));
            });
        }
        card(ui, tr("Readings"), |ui| {
            egui::Grid::new("readings").num_columns(2).spacing([14.0, 8.0]).show(ui, |ui| {
                ui.label(tr("Update every"));
                ui.add(Slider::new(&mut self.e.interval, 0.25..=10.0).logarithmic(true).step_by(0.25).suffix(" s"));
                ui.end_row();
                ui.label(tr("Smooth the numbers"));
                ui.add(Slider::new(&mut self.e.smoothing, 0.0..=10.0).step_by(0.5).suffix(" s"))
                    .on_hover_text(tr("0 = show every reading at once, higher = calmer"));
                ui.end_row();
                ui.label(tr("Temperature in"));
                ui.horizontal(|ui| {
                    choice(ui, &mut self.e.fahrenheit, false, "°C", 44.0);
                    choice(ui, &mut self.e.fahrenheit, true, "°F", 44.0);
                });
                ui.end_row();
            });
            ui.checkbox(&mut self.e.show_units, tr("Light up units (°C, W, MHz, %)"));
        });
    }

    fn extras(&mut self, ui: &mut Ui) {
        card(ui, tr("Heat warning"), |ui| {
            ui.checkbox(&mut self.e.heat_warning, tr("Display pulses red and shows the hot page"));
            ui.add_enabled_ui(self.e.heat_warning, |ui| {
                ui.horizontal(|ui| {
                    ui.label(tr("CPU from"));
                    ui.add(DragValue::new(&mut self.e.heat_cpu).range(30.0..=120.0).max_decimals(0).suffix(" °C"));
                    ui.add_space(12.0);
                    ui.label(tr("GPU from"));
                    ui.add(DragValue::new(&mut self.e.heat_gpu).range(30.0..=120.0).max_decimals(0).suffix(" °C"));
                });
            });
        });
        card(ui, tr("Night mode"), |ui| {
            ui.checkbox(&mut self.e.night, tr("Different brightness at night"));
            ui.add_enabled_ui(self.e.night, |ui| {
                ui.horizontal(|ui| {
                    ui.label(tr("from"));
                    ui.add(DragValue::new(&mut self.e.night_from).range(0..=23).suffix(tr(":00")));
                    ui.label(tr("up to"));
                    ui.add(DragValue::new(&mut self.e.night_until).range(0..=23).suffix(tr(":00")));
                    ui.add_space(12.0);
                    ui.add(Slider::new(&mut self.e.night_brightness, 0..=100).suffix(" %"));
                });
            });
        });
        card(ui, tr("Image"), |ui| {
            ui.checkbox(&mut self.e.color_correction, tr("Richer mixed colors"))
                .on_hover_text(tr("Compensates for LEDs showing orange, pink etc. too pale. Slightly darker overall."));
            ui.horizontal(|ui| {
                ui.label(tr("Frames per second"));
                ui.add(Slider::new(&mut self.e.fps, 5..=30));
            });
        });
        self.program(ui);
    }

    fn program(&mut self, ui: &mut Ui) {
        card(ui, tr("Program"), |ui| {
            ui.label(format!("RightSaidDisplay {}", update::VERSION));
            #[cfg(windows)]
            self.updates(ui);
            #[cfg(not(windows))]
            ui.label(RichText::new(tr("New versions are on GitHub:")).color(MUTED));
            let page = update::releases_page();
            if ui.link(&page).clicked() {
                update::open_url(&page);
            }
            ui.label(RichText::new(tr("Use at your own risk.")).color(MUTED));
        });
        #[cfg(windows)]
        if self.installed {
            card(ui, tr("Uninstall"), |ui| {
                let text = tr("Removes the program, the service and the start menu entry. You decide whether your settings stay.");
                ui.add(egui::Label::new(RichText::new(text).color(MUTED)).wrap());
                if ui.button(tr("Uninstall …")).clicked() {
                    let ctx = ui.ctx().clone();
                    self.updater.uninstall(move || ctx.request_repaint());
                }
                if let Some(p) = self.updater.uninstall_problem() {
                    warning(ui, &problem_text(&p));
                }
            });
        }
    }

    #[cfg(windows)]
    fn updates(&mut self, ui: &mut Ui) {
        use update::State;
        let state = self.updater.state();
        let wake = {
            let ctx = ui.ctx().clone();
            move || ctx.request_repaint()
        };
        ui.horizontal(|ui| {
            if ui.add_enabled(!state.busy(), Button::new(tr("Search for updates"))).clicked() {
                self.updater.check(wake.clone());
            }
            if state == State::Checking {
                ui.spinner();
                ui.label(tr("Searching …"));
            }
        });
        match &state {
            State::Idle | State::Checking => {}
            State::Current => {
                ui.label(RichText::new(tr("You have the latest version.")).color(ACCENT));
            }
            State::Available(release, problem) => {
                ui.label(RichText::new(format!("{} {}", tr("New version:"), release.version)).color(ACCENT).strong());
                if !release.notes.is_empty() {
                    egui::Frame::new().fill(BACKGROUND).corner_radius(6).inner_margin(8).show(ui, |ui| {
                        egui::ScrollArea::vertical().max_height(150.0).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.add(egui::Label::new(RichText::new(&release.notes).color(MUTED)).wrap());
                        });
                    });
                }
                ui.horizontal(|ui| {
                    if ui.button(tr("Update now")).clicked() {
                        self.updater.install(release.clone(), wake.clone());
                    }
                    if ui.button(tr("Release page")).clicked() {
                        update::open_url(&release.page);
                    }
                });
                if !self.installed {
                    warning(ui, tr("Updating only works with the installed program. Please download the new version from GitHub."));
                } else if let Some(p) = problem {
                    warning(ui, &problem_text(p));
                }
            }
            State::Downloading { done, total } => {
                let mb = |b: u64| b as f32 / 1_000_000.0;
                let share = if *total > 0 { (*done as f32 / *total as f32).min(1.0) } else { 0.0 };
                let text = format!("{} {:.1} / {:.1} MB", tr("Downloading …"), mb(*done), mb(*total));
                ui.add(egui::ProgressBar::new(share).text(text));
            }
            State::Confirming => {
                ui.label(tr("Please confirm the Windows prompt."));
            }
            State::Launched => {
                ui.label(tr("The update is being installed. The window opens again afterwards."));
            }
            State::Failed(p) => warning(ui, &problem_text(p)),
        }
        let hint = tr("Updates come straight from GitHub. Windows asks for administrator rights once. You can also download every version yourself:");
        ui.add(egui::Label::new(RichText::new(hint).color(MUTED)).wrap());
    }

    fn profiles_page(&mut self, ui: &mut Ui) {
        card(ui, tr("Presets"), |ui| {
            ui.label(RichText::new(tr("Change only the lighting, not the displayed readings.")).color(MUTED));
            ui.horizontal_wrapped(|ui| {
                for v in &presets::PRESETS {
                    if ui.add(Button::new(tr(v.0)).min_size(vec2(120.0, 32.0))).clicked() {
                        presets::apply(&mut self.e, v);
                    }
                }
            });
        });
        card(ui, tr("Your profiles"), |ui| {
            let profile = match &mut self.profile {
                Ok(p) => p,
                Err(f) => {
                    ui.add(egui::Label::new(RichText::new(&*f).color(WARNING)).wrap());
                    return;
                }
            };
            let mut changed = false;
            ui.horizontal(|ui| {
                let field = egui::TextEdit::singleline(&mut self.profile_name).char_limit(40).hint_text(tr("Name"));
                ui.add(field.desired_width(220.0));
                let name = self.profile_name.trim();
                let button = if profile.contains_key(name) { tr("Overwrite") } else { tr("Save") };
                if ui.add_enabled(!name.is_empty(), Button::new(button)).clicked() {
                    profile.insert(name.to_string(), self.e.clone());
                    self.profile_name.clear();
                    changed = true;
                }
            });
            let mut removed = None;
            for (name, content) in profile.iter() {
                ui.horizontal(|ui| {
                    if ui.add(Button::new(name).selected(*content == self.e).min_size(vec2(220.0, 32.0))).clicked() {
                        self.e = content.clone();
                    }
                    if ui.button(tr("Delete")).clicked() {
                        removed = Some(name.clone());
                    }
                });
            }
            if let Some(name) = removed {
                profile.remove(&name);
                changed = true;
            }
            if changed {
                self.error = save_profiles(profile).err();
            }
        });
        card(ui, tr("Defaults"), |ui| {
            if !self.confirm_reset {
                if ui.button(tr("Reset everything to defaults")).clicked() {
                    self.confirm_reset = true;
                }
                return;
            }
            ui.label(tr("All settings go back to how they were after installation. Your profiles stay."));
            ui.horizontal(|ui| {
                if ui.button(tr("Reset")).clicked() {
                    self.e = Settings::default();
                    self.zone = DIGITS;
                    self.confirm_reset = false;
                }
                if ui.button(tr("Cancel")).clicked() {
                    self.confirm_reset = false;
                }
            });
        });
    }
}

fn metric_picker(ui: &mut Ui, id: &str, metric: &mut Metric, measurable_only: bool) {
    ComboBox::from_id_salt(id).selected_text(tr(metric.name())).width(160.0).height(420.0).show_ui(ui, |ui| {
        for (w, name) in Metric::ALL {
            if !measurable_only || w.is_measurable() {
                ui.selectable_value(metric, w, tr(name));
            }
        }
    });
}

/// Color wheel, sliders and swatches
fn color_picker(ui: &mut Ui, color: &mut Color) {
    ui.push_id(ui.next_auto_id(), |ui| {
        ui.horizontal(|ui| {
            color_wheel(ui, color);
            ui.add_space(12.0);
            ui.vertical(|ui| {
                for (i, name) in [tr("Red"), tr("Green"), tr("Blue")].into_iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.add_sized([40.0, 28.0], egui::Label::new(name));
                        ui.add(Slider::new(&mut color[i], 0..=255));
                    });
                }
                ui.horizontal(|ui| {
                    for f in SWATCHES {
                        let (r, a) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
                        let border = if *color == f { Color32::WHITE } else { BORDER };
                        let fill_color = Color32::from_rgb(f[0], f[1], f[2]);
                        ui.painter().rect(r, 5.0, fill_color, Stroke::new(2.0, border), StrokeKind::Inside);
                        if a.clicked() {
                            *color = f;
                        }
                    }
                });
            });
        });
    });
}

fn color_wheel(ui: &mut Ui, color: &mut Color) {
    let (area, response) = ui.allocate_exact_size(Vec2::splat(150.0), Sense::click_and_drag());
    let (center, aussen, inner) = (area.center(), 72.0, 54.0);
    let mut net = Mesh::default();
    let parts = 96;
    for i in 0..=parts {
        let t = i as f32 / parts as f32;
        let direction = Vec2::angled(t * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2);
        let [r, g, b] = display::hue_color(t);
        let f = Color32::from_rgb(r, g, b);
        net.colored_vertex(center + direction * inner, f);
        net.colored_vertex(center + direction * aussen, f);
        if i < parts {
            let n = i * 2;
            net.add_triangle(n, n + 1, n + 2);
            net.add_triangle(n + 1, n + 3, n + 2);
        }
    }
    let p = ui.painter();
    p.add(Shape::mesh(net));
    let [r, g, b] = *color;
    p.circle(center, 36.0, Color32::from_rgb(r, g, b), Stroke::new(1.0, BORDER));
    if r != g || g != b {
        let h = hue_of(*color);
        let direction = Vec2::angled(h * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2);
        p.circle_stroke(center + direction * 63.0, 8.0, Stroke::new(2.5, Color32::WHITE));
    }
    if let Some(position) = response.interact_pointer_pos() {
        let d = position - center;
        if d.length() > 20.0 {
            let h = (d.angle() + std::f32::consts::FRAC_PI_2) / std::f32::consts::TAU;
            *color = display::hue_color(h);
        }
    }
}

/// Hue 0..1 from sRGB values, inverse of `display::hue_color`
fn hue_of(f: Color) -> f32 {
    let [r, g, b] = f.map(|k| k as f32);
    let (largest, smallest) = (r.max(g).max(b), r.min(g).min(b));
    let d = largest - smallest;
    if d == 0.0 {
        return 0.0;
    }
    let h = if largest == r {
        (g - b) / d
    } else if largest == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (h / 6.0).rem_euclid(1.0)
}

fn warning(ui: &mut Ui, text: &str) {
    ui.add(egui::Label::new(RichText::new(text).color(WARNING)).wrap());
}

#[cfg(windows)]
fn problem_text(p: &update::Problem) -> String {
    if p.detail.is_empty() { tr(p.text).to_string() } else { format!("{} ({})", tr(p.text), p.detail) }
}

fn card(ui: &mut Ui, title: &str, content: impl FnOnce(&mut Ui)) {
    egui::Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(10)
        .inner_margin(14)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(title).size(15.0).strong());
            ui.add_space(2.0);
            content(ui);
        });
    ui.add_space(4.0);
}

fn choice<T: PartialEq>(ui: &mut Ui, metric: &mut T, this_one: T, name: &str, width: f32) {
    let chosen = *metric == this_one;
    let button = Button::new(name).selected(chosen).min_size(vec2(width, 32.0));
    if ui.add(button).clicked() {
        *metric = this_one;
    }
}

impl eframe::App for Window {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let time = now();
        if time >= self.next_status {
            self.next_status = time + (self.e.interval as f64 / 2.0).min(0.5);
            if let Some(s) = Status::read() {
                self.status = Some(s);
            }
        }

        egui::CentralPanel::default().frame(egui::Frame::new().fill(BACKGROUND).inner_margin(18)).show(ui, |ui| {
            let full = ui.available_rect_before_wrap();
            let links = Rect::from_min_size(full.min, vec2(400.0, full.height()));
            let right = Rect::from_min_max(pos2(links.max.x + 18.0, full.min.y), full.max);

            ui.scope_builder(egui::UiBuilder::new().max_rect(links), |ui| {
                self.preview(ui);
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let name = if self.e.on { tr("Switched on") } else { tr("Switched off") };
                    if ui.add(Button::new(name).selected(self.e.on).min_size(vec2(120.0, 32.0))).clicked() {
                        self.e.on = !self.e.on;
                    }
                    ui.label(tr("Brightness"));
                    ui.spacing_mut().slider_width = 110.0;
                    ui.add(Slider::new(&mut self.e.brightness, 0..=250).suffix(" %"));
                });
                if self.e.brightness > 100 {
                    let t = tr("Brighter than the original software. The total current stays limited, so this mostly affects saturated colors and hardly white.");
                    ui.add(egui::Label::new(RichText::new(t).color(MUTED)).wrap());
                }
                ui.add_space(6.0);
                self.status_line(ui);
                self.dark_digits(ui);
            });
            ui.scope_builder(egui::UiBuilder::new().max_rect(right), |ui| {
                ui.horizontal(|ui| {
                    for (r, name) in [
                        (Tab::Light, "Lighting"),
                        (Tab::Display, "Display"),
                        (Tab::Extras, "Extras"),
                        (Tab::Profile, "Profiles"),
                    ] {
                        choice(ui, &mut self.tab, r, tr(name), 110.0);
                    }
                });
                ui.add_space(6.0);
                egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| match self.tab {
                    Tab::Light => self.light(ui),
                    Tab::Display => self.display(ui),
                    Tab::Extras => self.extras(ui),
                    Tab::Profile => self.profiles_page(ui),
                });
            });
        });

        #[cfg(feature = "screenshot")]
        {
            if let Ok(r) = std::env::var("TAB") {
                self.tab = [Tab::Light, Tab::Display, Tab::Extras, Tab::Profile][r.parse::<usize>().unwrap()];
            }
            screenshot(ui.ctx());
        }

        // The installer replaces the program file and opens the window again
        #[cfg(windows)]
        if self.updater.state() == update::State::Launched {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }

        // Save immediately, the service picks up changes by itself.
        if self.e != self.saved {
            self.error = self.e.save().err();
            self.saved = self.e.clone();
        }
        let clock = if self.e.on && self.e.moves() { 40 } else { 250 };
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(clock));
    }
}

#[cfg(feature = "screenshot")]
fn screenshot(ctx: &egui::Context) {
    if ctx.cumulative_frame_nr() == 20 {
        let c = ctx.clone();
        ctx.request_screenshot(move |b| {
            println!("{} {}", b.resolution()[0], b.resolution()[1]);
            let raw: Vec<u8> = b.pixels().iter().flat_map(|p| p.to_array()).collect();
            std::fs::write(std::env::var("SCREENSHOT").unwrap(), raw).unwrap();
            c.send_viewport_cmd(egui::ViewportCommand::Close);
        });
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn hue_inverts_hue_color() {
        for i in 0..60 {
            let h = i as f32 / 60.0;
            assert!((super::hue_of(crate::display::hue_color(h)) - h).abs() < 0.01, "{h}");
        }
    }
}
