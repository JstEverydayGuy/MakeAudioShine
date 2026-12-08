use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, CornerRadius, FontFamily, FontId, Layout, Rect,
    Response, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2,
};

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Color32,
    pub side: Color32,
    pub card: Color32,
    pub accent: Color32,
    pub line: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub side_ink: Color32,
    pub card_ink: Color32,
    pub accent_ink: Color32,
}

pub fn mix(a: Color32, b: Color32, weight: f32) -> Color32 {
    let channel = |x: u8, y: u8| (x as f32 * (1.0 - weight) + y as f32 * weight).round() as u8;
    Color32::from_rgb(
        channel(a.r(), b.r()),
        channel(a.g(), b.g()),
        channel(a.b(), b.b()),
    )
}

fn ink(color: Color32) -> Color32 {
    let linear = |v: u8| {
        let v = f32::from(v) / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    let luma = 0.2126 * linear(color.r()) + 0.7152 * linear(color.g()) + 0.0722 * linear(color.b());
    if luma > 0.179 {
        Color32::from_rgb(16, 19, 26)
    } else {
        Color32::from_rgb(245, 248, 252)
    }
}

impl Palette {
    pub fn new(colors: [[u8; 3]; 4]) -> Self {
        let [bg, side, card, accent] = colors.map(|[r, g, b]| Color32::from_rgb(r, g, b));
        Self {
            bg,
            side,
            card,
            accent,
            line: mix(side, card, 0.55),
            text: ink(bg),
            muted: mix(ink(bg), bg, 0.23),
            side_ink: ink(side),
            card_ink: ink(card),
            accent_ink: ink(accent),
        }
    }

    pub fn apply(self, ctx: &egui::Context) {
        let mut style = (*ctx.style()).clone();
        let v = &mut style.visuals;
        v.panel_fill = self.bg;
        v.window_fill = self.side;
        v.window_stroke = Stroke::new(1.0_f32, self.line);
        v.window_corner_radius = 13.into();
        v.menu_corner_radius = 10.into();
        v.extreme_bg_color = self.bg;
        v.override_text_color = Some(self.text);
        v.selection.bg_fill = mix(self.side, self.accent, 0.45);
        v.hyperlink_color = self.accent;
        for (widget, fill, border) in [
            (&mut v.widgets.inactive, self.card, self.line),
            (
                &mut v.widgets.hovered,
                mix(self.card, self.accent, 0.16),
                self.accent,
            ),
            (
                &mut v.widgets.active,
                mix(self.card, self.accent, 0.25),
                self.accent,
            ),
            (&mut v.widgets.open, self.side, self.accent),
        ] {
            widget.bg_fill = fill;
            widget.weak_bg_fill = fill;
            widget.bg_stroke = Stroke::new(1.0_f32, border);
            widget.fg_stroke.color = ink(fill);
            widget.corner_radius = 7.into();
        }
        style.spacing.scroll = egui::style::ScrollStyle::thin();
        style.spacing.scroll.bar_width = 5.0;
        style.spacing.interact_size.y = 28.0;
        ctx.set_style(style);
    }
}

#[derive(Clone, Copy)]
pub enum Weight {
    Regular,
    Medium,
    SemiBold,
    Bold,
}

impl Weight {
    fn name(self) -> &'static str {
        match self {
            Self::Regular => "encode-regular",
            Self::Medium => "encode-medium",
            Self::SemiBold => "encode-semibold",
            Self::Bold => "encode-bold",
        }
    }
}

pub fn font(size: f32, weight: Weight) -> FontId {
    let family = match weight {
        Weight::Regular => FontFamily::Proportional,
        _ => FontFamily::Name(weight.name().into()),
    };
    FontId::new(size, family)
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let fallback = fonts.families[&FontFamily::Proportional].clone();
    for (weight, data) in [
        (
            Weight::Regular,
            include_bytes!("../assets/fonts/EncodeSansSemiExpanded-Regular.ttf").as_slice(),
        ),
        (
            Weight::Medium,
            include_bytes!("../assets/fonts/EncodeSansSemiExpanded-Medium.ttf").as_slice(),
        ),
        (
            Weight::SemiBold,
            include_bytes!("../assets/fonts/EncodeSansSemiExpanded-SemiBold.ttf").as_slice(),
        ),
        (
            Weight::Bold,
            include_bytes!("../assets/fonts/EncodeSansSemiExpanded-Bold.ttf").as_slice(),
        ),
    ] {
        let name = weight.name().to_owned();
        fonts
            .font_data
            .insert(name.clone(), egui::FontData::from_static(data).into());
        let family = font(14.0, weight).family;
        fonts.families.insert(
            family,
            std::iter::once(name).chain(fallback.clone()).collect(),
        );
    }
    ctx.set_fonts(fonts);
}

#[derive(Clone, Copy, Hash, PartialEq, Eq)]
pub enum Icon {
    Wave,
    Settings,
    Folder,
    Plus,
    Search,
    Volume,
    Music,
    Stop,
    Play,
    Pause,
    Repeat,
    Mute,
    Close,
    Minimize,
    Restore,
    Mic,
    MicOff,
    Stacked,
    Split,
    Row,
    Tile,
    Edit,
    Move,
    Delete,
    Up,
    Down,
}

impl Icon {
    fn svg(self) -> &'static [u8] {
        macro_rules! lucide {
            ($name:literal) => {
                include_bytes!(concat!("../assets/lucide/", $name, ".svg"))
            };
        }
        match self {
            Self::Wave => lucide!("audio-lines"),
            Self::Settings => lucide!("settings"),
            Self::Folder => lucide!("folder"),
            Self::Plus => lucide!("plus"),
            Self::Search => lucide!("search"),
            Self::Volume => lucide!("volume-2"),
            Self::Music => lucide!("music"),
            Self::Stop | Self::Tile => lucide!("square"),
            Self::Play => lucide!("play"),
            Self::Pause => lucide!("pause"),
            Self::Repeat => lucide!("repeat"),
            Self::Mute => lucide!("volume-x"),
            Self::Close => lucide!("x"),
            Self::Minimize => lucide!("minus"),
            Self::Restore => lucide!("copy"),
            Self::Mic => lucide!("mic"),
            Self::MicOff => lucide!("mic-off"),
            Self::Stacked => lucide!("layout-grid"),
            Self::Split => lucide!("columns-2"),
            Self::Row => lucide!("rectangle-horizontal"),
            Self::Edit => lucide!("pencil"),
            Self::Move => lucide!("folder-input"),
            Self::Delete => lucide!("trash-2"),
            Self::Up => lucide!("chevron-up"),
            Self::Down => lucide!("chevron-down"),
        }
    }

    fn rasterize(self, size: u32) -> resvg::tiny_skia::Pixmap {
        let tree = resvg::usvg::Tree::from_data(self.svg(), &resvg::usvg::Options::default())
            .expect("embedded Lucide SVG");
        let mut pixmap = resvg::tiny_skia::Pixmap::new(size, size).unwrap();
        let scale = size as f32 / tree.size().width();
        resvg::render(
            &tree,
            resvg::tiny_skia::Transform::from_scale(scale, scale),
            &mut pixmap.as_mut(),
        );
        pixmap
    }

    pub fn paint(self, ui: &Ui, center: egui::Pos2, size: f32, color: Color32) {
        let ctx = ui.ctx();
        let key = egui::Id::new(("lucide", self));
        let cached = ctx.data(|d| d.get_temp::<egui::TextureHandle>(key));
        let texture = cached.unwrap_or_else(|| {
            const SIZE: usize = 96;
            let mut pixmap = self.rasterize(SIZE as u32);
            // Use the alpha mask so the original SVG stroke color cannot affect theme tinting.
            for pixel in pixmap.data_mut().chunks_exact_mut(4) {
                let alpha = pixel[3];
                pixel[..3].fill(alpha);
            }
            let image = egui::ColorImage::from_rgba_premultiplied([SIZE, SIZE], pixmap.data());
            let texture = ctx.load_texture(
                format!("lucide-{key:?}"),
                image,
                egui::TextureOptions::LINEAR,
            );
            ctx.data_mut(|d| d.insert_temp(key, texture.clone()));
            texture
        });
        ui.painter().image(
            texture.id(),
            Rect::from_center_size(center, Vec2::splat(size)),
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            color,
        );
    }
}

pub fn window_icon() -> egui::IconData {
    const SIZE: usize = 64;
    const MARK: usize = 48;
    const INSET: usize = (SIZE - MARK) / 2;
    let p = Palette::new(crate::storage::OCEAN);
    let wave = Icon::Wave.rasterize(MARK as u32);
    let mut rgba = p.side.to_array().repeat(SIZE * SIZE);
    for (i, pixel) in wave.data().chunks_exact(4).enumerate() {
        let row = i / MARK + INSET;
        let col = i % MARK + INSET;
        let offset = 4 * (row * SIZE + col);
        rgba[offset..offset + 4]
            .copy_from_slice(&mix(p.side, p.accent, f32::from(pixel[3]) / 255.0).to_array());
    }
    egui::IconData {
        rgba,
        width: SIZE as u32,
        height: SIZE as u32,
    }
}

pub fn region<R>(
    ui: &mut Ui,
    id: impl std::hash::Hash,
    rect: Rect,
    body: impl FnOnce(&mut Ui) -> R,
) -> R {
    let mut child = ui.new_child(
        UiBuilder::new()
            .id_salt(id)
            .max_rect(rect)
            .layout(Layout::top_down(Align::Min)),
    );
    child.set_clip_rect(ui.clip_rect().intersect(rect));
    body(&mut child)
}

pub fn text(ui: &Ui, rect: Rect, align: Align2, value: &str, font: FontId, color: Color32) {
    let mut job = egui::text::LayoutJob::simple_singleline(value.to_owned(), font, color);
    job.wrap.max_width = rect.width().max(0.0);
    job.wrap.max_rows = 1;
    let galley = ui.fonts(|fonts| fonts.layout_job(job));
    let position = align.align_size_within_rect(galley.size(), rect).min;
    ui.painter()
        .with_clip_rect(rect.intersect(ui.clip_rect()))
        .galley(position, galley, color);
}

pub fn hit(ui: &Ui, rect: Rect, id: impl std::hash::Hash, title: &str) -> Response {
    button_response(ui, rect, id, title, Sense::click())
}

pub fn button_response(
    ui: &Ui,
    rect: Rect,
    id: impl std::hash::Hash,
    title: &str,
    sense: Sense,
) -> Response {
    let response = ui.interact(rect, ui.make_persistent_id(id), sense);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), title)
    });
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect.expand(2.0),
            9,
            Stroke::new(1.0_f32, ui.visuals().widgets.hovered.bg_stroke.color),
            StrokeKind::Outside,
        );
    }
    response
}

pub fn tool(ui: &Ui, rect: Rect, icon: Icon, label: &str, fill: Color32, ink: Color32) -> Response {
    let response = hit(ui, rect, label, label);
    let hover =
        ui.ctx()
            .animate_bool_with_time(response.id.with("hover"), response.hovered(), 0.12);
    let fill = mix(fill, ink, hover * 0.12);
    ui.painter()
        .rect_filled(rect, CornerRadius::same((rect.height() / 2.0) as u8), fill);
    icon.paint(
        ui,
        rect.center(),
        (rect.height() * 0.56).clamp(15.0, 20.0),
        ink,
    );
    response.on_hover_text(label)
}

pub fn action(
    ui: &Ui,
    rect: Rect,
    label: &str,
    icon: Option<Icon>,
    fill: Color32,
    ink: Color32,
) -> Response {
    let response = hit(ui, rect, label, label);
    let hover =
        ui.ctx()
            .animate_bool_with_time(response.id.with("hover"), response.hovered(), 0.12);
    ui.painter()
        .rect_filled(rect, 9, mix(fill, ink, hover * 0.10));
    let font = font(13.0, Weight::Bold);
    if let Some(icon) = icon {
        let label_size = ui
            .painter()
            .layout_no_wrap(label.to_owned(), font.clone(), ink)
            .size();
        let left = rect.center().x - (label_size.x + 25.0) / 2.0;
        icon.paint(ui, pos2(left + 9.0, rect.center().y), 18.0, ink);
        let text_rect = Rect::from_min_max(pos2(left + 25.0, rect.top()), rect.max);
        text(ui, text_rect, Align2::LEFT_CENTER, label, font, ink);
    } else {
        text(ui, rect, Align2::CENTER_CENTER, label, font, ink);
    }
    response
}

pub fn line(ui: &Ui, x1: f32, x2: f32, y: f32, color: Color32) {
    ui.painter().hline(x1..=x2, y, Stroke::new(1.0_f32, color));
}

pub fn range(
    ui: &mut Ui,
    rect: Rect,
    label: &str,
    value: &mut f32,
    enabled: bool,
    p: Palette,
) -> Response {
    // Let egui handle keyboard, drag, focus and accessibility, then draw the CSS-style track.
    let response = region(ui, label, rect, |ui| {
        ui.spacing_mut().slider_width = rect.width();
        ui.spacing_mut().interact_size.y = rect.height();

        ui.scope(|ui| {
            ui.set_opacity(0.0);
            ui.add_enabled(
                enabled,
                egui::Slider::new(value, 0.0..=1.0)
                    .show_value(false)
                    .text("")
                    .trailing_fill(false),
            )
        })
        .inner
    });
    let rail = Rect::from_center_size(rect.center(), vec2(rect.width(), 5.0));
    let mut fill = rail;
    fill.max.x = egui::lerp(rail.x_range(), value.clamp(0.0, 1.0));
    ui.painter().rect_filled(rail, 3, p.line);
    if enabled {
        let hover = ui.ctx().animate_bool_with_time(
            response.id.with("thumb"),
            response.hovered() || response.dragged() || response.has_focus(),
            0.12,
        );
        ui.painter().rect_filled(fill, 3, p.accent);
        ui.painter()
            .circle_filled(pos2(fill.right(), rail.center().y), 5.5 + hover, p.accent);
    }
    if response.has_focus() {
        ui.painter()
            .rect_stroke(rect, 4, Stroke::new(1.0_f32, p.accent), StrokeKind::Inside);
    }
    response.on_hover_text(label)
}
