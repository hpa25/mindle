use eframe::egui::{
    self, Color32, FontData, FontDefinitions, FontFamily, FontId, Painter, Pos2, Rect, Shape,
    Stroke, Vec2,
};

#[derive(Clone, Copy)]
pub struct Colors {
    pub bg: Color32,
    pub dot: Color32,
    pub ink: Color32,
    pub ink_soft: Color32,
    pub muted: Color32,
    pub line: Color32,
    pub line_strong: Color32,
    pub card: Color32,
    pub card_line: Color32,
    pub hover: Color32,
    pub header: Color32,
    pub dock_bg: Color32,
    pub popover: Color32,
    pub root_bg: Color32,
    pub root_ink: Color32,
    pub root_muted: Color32,
    pub root_line: Color32,
    pub ring_bg: Color32,
    pub toast_bg: Color32,
    pub toast_ink: Color32,
    pub toast_line: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub danger: Color32,
    pub danger_soft: Color32,
    pub warning: Color32,
    pub shadow: Color32,
}

impl Colors {
    pub fn light() -> Self {
        Self {
            bg: Color32::from_rgb(0xf6, 0xf4, 0xef),
            dot: Color32::from_rgb(0xd8, 0xd2, 0xc6),
            ink: Color32::from_rgb(0x23, 0x26, 0x2e),
            ink_soft: Color32::from_rgb(0x3b, 0x3f, 0x4a),
            muted: Color32::from_rgb(0x7c, 0x80, 0x8b),
            line: Color32::from_rgb(0xe8, 0xe4, 0xdb),
            line_strong: Color32::from_rgb(0xdb, 0xd5, 0xc9),
            card: Color32::from_rgb(0xff, 0xff, 0xff),
            card_line: Color32::from_rgb(0xea, 0xe5, 0xdc),
            hover: Color32::from_rgba_unmultiplied(35, 38, 46, 14),
            header: Color32::from_rgb(0xf9, 0xf7, 0xf2),
            dock_bg: Color32::from_rgb(0xfd, 0xfc, 0xf9),
            popover: Color32::WHITE,
            root_bg: Color32::from_rgb(0x23, 0x26, 0x2e),
            root_ink: Color32::from_rgb(0xf7, 0xf4, 0xec),
            root_muted: Color32::from_rgb(0xa6, 0xab, 0xb7),
            root_line: Color32::from_rgb(0x36, 0x3a, 0x45),
            ring_bg: Color32::from_rgb(0xe7, 0xe2, 0xd8),
            toast_bg: Color32::from_rgb(0x23, 0x26, 0x2e),
            toast_ink: Color32::from_rgb(0xf6, 0xf3, 0xec),
            toast_line: Color32::from_rgb(0x3b, 0x3f, 0x49),
            accent: Color32::from_rgb(0x4f, 0x91, 0xd6),
            accent_soft: Color32::from_rgb(0xea, 0xf1, 0xfc),
            danger: Color32::from_rgb(0xd2, 0x57, 0x57),
            danger_soft: Color32::from_rgb(0xfb, 0xec, 0xeb),
            warning: Color32::from_rgb(0xe2, 0xa0, 0x3f),
            shadow: Color32::from_rgba_unmultiplied(51, 43, 26, 22),
        }
    }

    pub fn dark() -> Self {
        Self {
            bg: Color32::from_rgb(0x12, 0x14, 0x19),
            dot: Color32::from_rgb(0x27, 0x2b, 0x34),
            ink: Color32::from_rgb(0xec, 0xee, 0xf4),
            ink_soft: Color32::from_rgb(0xc6, 0xca, 0xd4),
            muted: Color32::from_rgb(0x8b, 0x91, 0xa0),
            line: Color32::from_rgb(0x27, 0x2b, 0x34),
            line_strong: Color32::from_rgb(0x36, 0x3b, 0x47),
            card: Color32::from_rgb(0x1a, 0x1d, 0x24),
            card_line: Color32::from_rgb(0x2a, 0x2f, 0x3a),
            hover: Color32::from_rgba_unmultiplied(255, 255, 255, 15),
            header: Color32::from_rgb(0x15, 0x18, 0x1e),
            dock_bg: Color32::from_rgb(0x1b, 0x1e, 0x26),
            popover: Color32::from_rgb(0x20, 0x24, 0x2d),
            root_bg: Color32::from_rgb(0xf0, 0xed, 0xe5),
            root_ink: Color32::from_rgb(0x1b, 0x1e, 0x25),
            root_muted: Color32::from_rgb(0x68, 0x6c, 0x76),
            root_line: Color32::from_rgb(0xd9, 0xd4, 0xc8),
            ring_bg: Color32::from_rgb(0x2c, 0x31, 0x3b),
            toast_bg: Color32::from_rgb(0xf0, 0xed, 0xe5),
            toast_ink: Color32::from_rgb(0x1e, 0x21, 0x28),
            toast_line: Color32::from_rgb(0xda, 0xd5, 0xc9),
            accent: Color32::from_rgb(0x7a, 0xa7, 0xff),
            accent_soft: Color32::from_rgba_unmultiplied(122, 167, 255, 30),
            danger: Color32::from_rgb(0xf0, 0x78, 0x78),
            danger_soft: Color32::from_rgba_unmultiplied(240, 120, 120, 32),
            warning: Color32::from_rgb(0xf3, 0xc5, 0x6c),
            shadow: Color32::from_rgba_unmultiplied(0, 0, 0, 92),
        }
    }
}

pub fn hex(value: &str) -> Color32 {
    let clean = value.trim_start_matches('#');
    if clean.len() != 6 {
        return Color32::GRAY;
    }
    let parse = |i: usize| u8::from_str_radix(&clean[i..i + 2], 16).unwrap_or(128);
    Color32::from_rgb(parse(0), parse(2), parse(4))
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let channel = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(
        channel(a.r(), b.r()),
        channel(a.g(), b.g()),
        channel(a.b(), b.b()),
        channel(a.a(), b.a()),
    )
}

pub fn alpha(color: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), a)
}

pub fn scale_alpha(color: Color32, factor: f32) -> Color32 {
    let a = (color.a() as f32 * factor.clamp(0.0, 1.0)) as u8;
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), a)
}

pub fn font(size: f32, semibold: bool) -> FontId {
    let family = if semibold {
        FontFamily::Name("semibold".into())
    } else {
        FontFamily::Proportional
    };
    FontId::new(size, family)
}

pub fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let regular = std::fs::read("C:/Windows/Fonts/segoeui.ttf").ok();
    let semibold = std::fs::read("C:/Windows/Fonts/seguisb.ttf")
        .ok()
        .or_else(|| std::fs::read("C:/Windows/Fonts/segoeui.ttf").ok());

    let base_family = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    let mut body = Vec::new();
    if let Some(bytes) = regular {
        fonts
            .font_data
            .insert("mindle_segoe".to_string(), FontData::from_owned(bytes));
        body.push("mindle_segoe".to_string());
    }
    body.extend(base_family.iter().cloned());
    fonts
        .families
        .insert(FontFamily::Proportional, body.clone());

    let mut semibold_family = Vec::new();
    if let Some(bytes) = semibold {
        fonts
            .font_data
            .insert("mindle_segoe_semibold".to_string(), FontData::from_owned(bytes));
        semibold_family.push("mindle_segoe_semibold".to_string());
    }
    semibold_family.extend(body);
    fonts.families.insert(
        FontFamily::Name("semibold".into()),
        semibold_family,
    );

    ctx.set_fonts(fonts);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Undo,
    Redo,
    Layout,
    Sun,
    Moon,
    More,
    Search,
    Close,
    Plus,
    Minus,
    Fit,
    Download,
    Upload,
    Keyboard,
    Sparkle,
    Trash,
    Palette,
    Pencil,
    Branch,
    Check,
}

fn q(rect: Rect, x: f32, y: f32) -> Pos2 {
    rect.min + Vec2::new(x * rect.width(), y * rect.height())
}

fn polyline(painter: &Painter, rect: Rect, points: &[(f32, f32)], stroke: Stroke) {
    let pts: Vec<Pos2> = points.iter().map(|(x, y)| q(rect, *x, *y)).collect();
    if pts.len() >= 2 {
        painter.add(Shape::line(pts, stroke));
    }
}

fn arc_points(rect: Rect, center: (f32, f32), radius: f32, start: f32, end: f32) -> Vec<Pos2> {
    let steps = 24;
    let mut pts = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let t = start + (end - start) * (i as f32 / steps as f32);
        let x = center.0 + radius * t.cos() / rect.width() * rect.width().min(rect.height());
        let y = center.1 + radius * t.sin() / rect.height() * rect.width().min(rect.height());
        pts.push(q(rect, x, y));
    }
    pts
}

pub fn draw_icon(painter: &Painter, icon: Icon, rect: Rect, color: Color32) {
    let s = rect.width().min(rect.height());
    let stroke_width = (s * 0.085).clamp(1.15, 2.2);
    let stroke = Stroke::new(stroke_width, color);
    let thin = Stroke::new((stroke_width * 0.82).max(1.0), color);
    let inner = Rect::from_center_size(rect.center(), Vec2::splat(s * 0.82));

    match icon {
        Icon::Undo => {
            painter.line_segment([q(inner, 0.28, 0.42), q(inner, 0.72, 0.42)], stroke);
            painter.line_segment([q(inner, 0.28, 0.42), q(inner, 0.40, 0.29)], stroke);
            painter.line_segment([q(inner, 0.28, 0.42), q(inner, 0.40, 0.55)], stroke);
            polyline(
                painter,
                inner,
                &[(0.72, 0.42), (0.77, 0.58), (0.64, 0.72), (0.46, 0.72)],
                thin,
            );
        }
        Icon::Redo => {
            painter.line_segment([q(inner, 0.72, 0.42), q(inner, 0.28, 0.42)], stroke);
            painter.line_segment([q(inner, 0.72, 0.42), q(inner, 0.60, 0.29)], stroke);
            painter.line_segment([q(inner, 0.72, 0.42), q(inner, 0.60, 0.55)], stroke);
            polyline(
                painter,
                inner,
                &[(0.28, 0.42), (0.23, 0.58), (0.36, 0.72), (0.54, 0.72)],
                thin,
            );
        }
        Icon::Layout => {
            let r = inner;
            let left = Rect::from_min_max(q(r, 0.18, 0.22), q(r, 0.46, 0.78));
            let top = Rect::from_min_max(q(r, 0.55, 0.22), q(r, 0.83, 0.46));
            let bottom = Rect::from_min_max(q(r, 0.55, 0.55), q(r, 0.83, 0.79));
            painter.rect_stroke(left, 1.5, thin);
            painter.rect_stroke(top, 1.5, thin);
            painter.rect_stroke(bottom, 1.5, thin);
        }
        Icon::Sun => {
            painter.circle_stroke(inner.center(), s * 0.15, thin);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.0;
                let inner_p = inner.center() + Vec2::new(a.cos(), a.sin()) * s * 0.25;
                let outer_p = inner.center() + Vec2::new(a.cos(), a.sin()) * s * 0.36;
                painter.line_segment([inner_p, outer_p], thin);
            }
        }
        Icon::Moon => {
            let center = (0.54, 0.5);
            let pts = arc_points(inner, center, 0.28, -1.1, 2.2);
            painter.add(Shape::line(pts, stroke));
            let pts2 = arc_points(inner, center, 0.28, 2.2, 4.4);
            painter.add(Shape::line(pts2, thin));
        }
        Icon::More => {
            for x in [0.27, 0.5, 0.73] {
                painter.circle_filled(q(inner, x, 0.5), s * 0.055, color);
            }
        }
        Icon::Search => {
            painter.circle_stroke(inner.center() - Vec2::splat(s * 0.06), s * 0.18, thin);
            painter.line_segment(
                [
                    inner.center() + Vec2::new(0.09, 0.09) * s,
                    inner.center() + Vec2::new(0.26, 0.26) * s,
                ],
                stroke,
            );
        }
        Icon::Close => {
            polyline(painter, inner, &[(0.28, 0.28), (0.72, 0.72)], stroke);
            polyline(painter, inner, &[(0.72, 0.28), (0.28, 0.72)], stroke);
        }
        Icon::Plus => {
            polyline(painter, inner, &[(0.5, 0.24), (0.5, 0.76)], stroke);
            polyline(painter, inner, &[(0.24, 0.5), (0.76, 0.5)], stroke);
        }
        Icon::Minus => {
            polyline(painter, inner, &[(0.24, 0.5), (0.76, 0.5)], stroke);
        }
        Icon::Fit => {
            let r = inner;
            for (a, b) in [
                ((0.16, 0.35), (0.16, 0.16)),
                ((0.16, 0.16), (0.35, 0.16)),
                ((0.65, 0.16), (0.84, 0.16)),
                ((0.84, 0.16), (0.84, 0.35)),
                ((0.16, 0.65), (0.16, 0.84)),
                ((0.16, 0.84), (0.35, 0.84)),
                ((0.65, 0.84), (0.84, 0.84)),
                ((0.84, 0.84), (0.84, 0.65)),
            ] {
                painter.line_segment([q(r, a.0, a.1), q(r, b.0, b.1)], thin);
            }
        }
        Icon::Download | Icon::Upload => {
            let up = icon == Icon::Upload;
            let (y1, y2, y3) = if up { (0.61, 0.28, 0.28) } else { (0.28, 0.61, 0.39) };
            painter.line_segment([q(inner, 0.5, y1), q(inner, 0.5, y2)], stroke);
            let tip = if up { 0.28 } else { 0.61 };
            let wing = if up { 0.13 } else { -0.12 };
            painter.line_segment([q(inner, 0.5, tip), q(inner, 0.36, tip + wing)], stroke);
            painter.line_segment([q(inner, 0.5, tip), q(inner, 0.64, tip + wing)], stroke);
            polyline(painter, inner, &[(0.22, y3), (0.22, 0.83), (0.78, 0.83), (0.78, y3)], thin);
        }
        Icon::Keyboard => {
            let r = Rect::from_min_max(q(inner, 0.15, 0.3), q(inner, 0.85, 0.7));
            painter.rect_stroke(r, 2.0, thin);
            for (x, y) in [(0.28, 0.45), (0.4, 0.45), (0.52, 0.45), (0.64, 0.45), (0.28, 0.57), (0.4, 0.57), (0.6, 0.57)] {
                painter.circle_filled(q(inner, x, y), s * 0.018, color);
            }
        }
        Icon::Sparkle => {
            let star = vec![
                q(inner, 0.5, 0.1),
                q(inner, 0.58, 0.41),
                q(inner, 0.88, 0.5),
                q(inner, 0.58, 0.59),
                q(inner, 0.5, 0.9),
                q(inner, 0.42, 0.59),
                q(inner, 0.12, 0.5),
                q(inner, 0.42, 0.41),
            ];
            painter.add(Shape::convex_polygon(star, color, Stroke::NONE));
            painter.circle_filled(q(inner, 0.82, 0.22), s * 0.035, color);
            painter.circle_filled(q(inner, 0.2, 0.78), s * 0.025, color);
        }
        Icon::Trash => {
            painter.line_segment([q(inner, 0.2, 0.28), q(inner, 0.8, 0.28)], thin);
            painter.line_segment([q(inner, 0.4, 0.2), q(inner, 0.6, 0.2)], thin);
            polyline(painter, inner, &[(0.29, 0.32), (0.34, 0.83), (0.66, 0.83), (0.71, 0.32)], thin);
            painter.line_segment([q(inner, 0.44, 0.42), q(inner, 0.46, 0.7)], thin);
            painter.line_segment([q(inner, 0.56, 0.42), q(inner, 0.54, 0.7)], thin);
        }
        Icon::Palette => {
            painter.circle_stroke(inner.center(), s * 0.3, thin);
            painter.circle_filled(inner.center() + Vec2::new(-s * 0.13, -s * 0.08), s * 0.045, color);
            painter.circle_filled(inner.center() + Vec2::new(0.0, -s * 0.15), s * 0.045, color);
            painter.circle_filled(inner.center() + Vec2::new(0.13, -s * 0.04), s * 0.045, color);
            painter.circle_filled(inner.center() + Vec2::new(-s * 0.02, s * 0.14), s * 0.04, color);
        }
        Icon::Pencil => {
            polyline(painter, inner, &[(0.25, 0.75), (0.68, 0.32)], stroke);
            polyline(painter, inner, &[(0.25, 0.75), (0.32, 0.6)], thin);
            polyline(painter, inner, &[(0.68, 0.32), (0.76, 0.4), (0.33, 0.83), (0.2, 0.86), (0.23, 0.72), (0.66, 0.29)], thin);
        }
        Icon::Branch => {
            painter.line_segment([q(inner, 0.3, 0.28), q(inner, 0.3, 0.72)], thin);
            painter.add(Shape::line(
                {
                    let mut p = Vec::new();
                    for i in 0..=16 {
                        let t = i as f32 / 16.0;
                        let x = 0.3 + 0.42 * t;
                        let y = 0.55 - 0.24 * (t * std::f32::consts::PI).sin() * 0.55;
                        p.push(q(inner, x, y));
                    }
                    p
                },
                thin,
            ));
            painter.circle_filled(q(inner, 0.3, 0.22), s * 0.07, color);
            painter.circle_filled(q(inner, 0.3, 0.78), s * 0.07, color);
            painter.circle_filled(q(inner, 0.78, 0.52), s * 0.07, color);
        }
        Icon::Check => {
            polyline(painter, inner, &[(0.24, 0.52), (0.43, 0.71), (0.78, 0.29)], Stroke::new(stroke_width * 1.1, color));
        }
    }
}
