//! The built-in UI kit: a calm, modern look on top of egui.

use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke, Vec2};

const ACCENT: Color32 = Color32::from_rgb(108, 92, 231);
const ACCENT_HOVER: Color32 = Color32::from_rgb(130, 116, 240);
const BG: Color32 = Color32::from_rgb(18, 18, 26);
const PANEL: Color32 = Color32::from_rgb(28, 28, 40);
const TEXT: Color32 = Color32::from_rgb(236, 236, 244);
const MUTED: Color32 = Color32::from_rgb(150, 150, 170);

pub struct Ui<'a> {
    inner: &'a mut egui::Ui,
    in_row: bool,
}

impl<'a> Ui<'a> {
    pub fn title(&mut self, t: String) {
        self.inner.label(RichText::new(t).size(28.0).strong().color(TEXT));
        self.inner.add_space(6.0);
    }
    pub fn text(&mut self, t: String) {
        self.inner.label(RichText::new(t).size(17.0).color(TEXT));
    }
    pub fn note(&mut self, t: String) {
        self.inner.label(RichText::new(t).size(14.0).color(MUTED));
    }
    pub fn button(&mut self, t: String) -> bool {
        let b = egui::Button::new(RichText::new(t).size(16.0).color(Color32::WHITE))
            .fill(ACCENT)
            .corner_radius(CornerRadius::same(10))
            .min_size(Vec2::new(0.0, 38.0));
        self.inner.add(b).clicked()
    }
    pub fn input(&mut self, value: &mut String, hint: String) {
        let width = if self.in_row { (self.inner.available_width() - 110.0).max(120.0) } else { f32::INFINITY };
        let edit = egui::TextEdit::singleline(value)
            .hint_text(hint)
            .desired_width(width)
            .margin(Margin::symmetric(10, 8))
            .font(egui::FontId::proportional(16.0));
        self.inner.add(edit);
    }
    pub fn slider_number(&mut self, value: &mut i64, low: i64, high: i64) {
        self.inner.add(egui::Slider::new(value, low..=high));
    }
    pub fn slider_decimal(&mut self, value: &mut f64, low: f64, high: f64) {
        self.inner.add(egui::Slider::new(value, low..=high));
    }
    pub fn checkbox(&mut self, value: &mut bool, label: String) {
        self.inner.checkbox(value, RichText::new(label).size(16.0));
    }
    pub fn progress(&mut self, p: f64) {
        self.inner.add(egui::ProgressBar::new(p.clamp(0.0, 1.0) as f32).show_percentage().fill(ACCENT));
    }
    pub fn divider(&mut self) {
        self.inner.separator();
    }
    pub fn space(&mut self) {
        self.inner.add_space(14.0);
    }
    pub fn row(&mut self, f: impl FnOnce(&mut Ui)) {
        self.inner.horizontal(|ui| f(&mut Ui { inner: ui, in_row: true }));
    }
    pub fn column(&mut self, f: impl FnOnce(&mut Ui)) {
        self.inner.vertical(|ui| f(&mut Ui { inner: ui, in_row: false }));
    }
    pub fn card(&mut self, f: impl FnOnce(&mut Ui)) {
        egui::Frame::new()
            .fill(PANEL)
            .corner_radius(CornerRadius::same(14))
            .inner_margin(Margin::same(16))
            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(45, 45, 62)))
            .show(self.inner, |ui| {
                ui.set_width(ui.available_width());
                f(&mut Ui { inner: ui, in_row: false })
            });
        self.inner.add_space(8.0);
    }
}

fn style(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = BG;
    v.extreme_bg_color = PANEL;
    v.selection.bg_fill = ACCENT;
    v.hyperlink_color = ACCENT_HOVER;
    v.widgets.inactive.corner_radius = CornerRadius::same(8);
    v.widgets.hovered.corner_radius = CornerRadius::same(8);
    v.widgets.active.corner_radius = CornerRadius::same(8);
    v.widgets.hovered.weak_bg_fill = ACCENT_HOVER;
    v.widgets.active.weak_bg_fill = ACCENT_HOVER;
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.spacing.item_spacing = Vec2::new(10.0, 10.0);
        s.spacing.button_padding = Vec2::new(16.0, 8.0);
    });
}

/// Opens a window and draws `body` every frame until it is closed.
pub fn window(title: String, width: f64, height: f64, mut body: impl FnMut(&mut Ui) + 'static) {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([width as f32, height as f32])
            .with_title(title.clone()),
        ..Default::default()
    };
    let shot = std::env::var("NHSP_SCREENSHOT").ok();
    let mut frames = 0u32;
    let mut styled = false;
    let result = eframe::run_simple_native(&title, options, move |ctx, _frame| {
        if !styled {
            style(ctx);
            styled = true;
        }
        egui::CentralPanel::default().frame(egui::Frame::new().fill(BG).inner_margin(Margin::same(24))).show(
            ctx,
            |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let mut u = Ui { inner: ui, in_row: false };
                    body(&mut u);
                });
            },
        );
        if let Some(path) = &shot {
            frames += 1;
            if frames == 10 {
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
            }
            ctx.input(|i| {
                for ev in &i.raw.events {
                    if let egui::Event::Screenshot { image, .. } = ev {
                        save_ppm(path, image);
                        std::process::exit(0);
                    }
                }
            });
            ctx.request_repaint();
        }
    });
    if let Err(e) = result {
        eprintln!("Problem: couldn't open the window: {e}");
        std::process::exit(1);
    }
}

fn save_ppm(path: &str, image: &egui::ColorImage) {
    let [w, h] = image.size;
    let mut data = format!("P6\n{w} {h}\n255\n").into_bytes();
    for px in &image.pixels {
        data.extend_from_slice(&[px.r(), px.g(), px.b()]);
    }
    let _ = std::fs::write(path, data);
}
