use egui::*;
use std::path::PathBuf;
pub const fn hex(n: u32) -> Color32 {
    Color32::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8)
}
#[derive(Clone, Copy)]
pub struct Ink {
    pub bg: Color32,
    pub paper: Color32,
    pub fg: Color32,
    pub sub: Color32,
    pub dim: Color32,
    pub line: Color32,
    pub tint: Color32,
    pub accent: Color32,
    pub solid: Color32,
    pub green: Color32,
    pub red: Color32,
    pub edge: Color32,
    pub drop: Color32,
}
pub fn ink(dark: bool) -> Ink {
    if dark {
        Ink {
            bg: hex(0x10111a),
            paper: hex(0x191b27),
            fg: hex(0xf5f5ff),
            sub: hex(0xb1b7d0),
            dim: hex(0x919ab5),
            line: hex(0x303447),
            tint: hex(0x2e2752),
            accent: hex(0xb39eff),
            solid: hex(0x704dee),
            green: hex(0x61e0bc),
            red: hex(0xff899b),
            edge: hex(0x775fcd),
            drop: hex(0x1f2032),
        }
    } else {
        Ink {
            bg: hex(0xf6f7fb),
            paper: Color32::WHITE,
            fg: hex(0x181c33),
            sub: hex(0x59627a),
            dim: hex(0x707991),
            line: hex(0xe0e3ee),
            tint: hex(0xefeaff),
            accent: hex(0x6342e8),
            solid: hex(0x6544ed),
            green: hex(0x088764),
            red: hex(0xc63752),
            edge: hex(0xb5a2fa),
            drop: hex(0xf9f8ff),
        }
    }
}
pub fn colors(ui: &Ui) -> Ink {
    ink(ui.visuals().dark_mode)
}
pub fn font(z: f32, bold: bool) -> FontId {
    FontId::new(
        z,
        if bold {
            FontFamily::Name("bold".into())
        } else {
            FontFamily::Proportional
        },
    )
}
pub fn rt(t: impl ToString, z: f32, c: Color32, b: bool) -> RichText {
    RichText::new(t.to_string()).font(font(z, b)).color(c)
}
pub fn txt(ui: &mut Ui, t: impl ToString, z: f32, c: Color32, b: bool) {
    ui.label(rt(t, z, c, b));
}
pub fn label(ui: &mut Ui, t: impl ToString) {
    txt(ui, t, 13., colors(ui).sub, false)
}
pub fn theme(ctx: &Context, dark: bool) {
    let mut defs = FontDefinitions::default();
    let dir = PathBuf::from(std::env::var_os("WINDIR").unwrap_or_default()).join("Fonts");
    for (key, file, family) in [
        ("body", "segoeui.ttf", FontFamily::Proportional),
        ("bold", "seguisb.ttf", FontFamily::Name("bold".into())),
        ("icon", "segmdl2.ttf", FontFamily::Name("icon".into())),
    ] {
        let mut all = defs.families[&FontFamily::Proportional].clone();
        if let Ok(data) = std::fs::read(dir.join(file)) {
            defs.font_data
                .insert(key.into(), FontData::from_owned(data).into());
            all.insert(0, key.to_string());
        }
        defs.families.insert(family, all);
    }
    ctx.set_fonts(defs);
    let c = ink(dark);
    let mut st = Style::default();
    let (th, mut v) = if dark {
        (Theme::Dark, Visuals::dark())
    } else {
        (Theme::Light, Visuals::light())
    };
    v.override_text_color = Some(c.fg);
    v.panel_fill = c.bg;
    v.window_fill = c.paper;
    v.extreme_bg_color = c.paper;
    v.faint_bg_color = c.bg;
    v.selection.bg_fill = c.solid;
    v.selection.stroke = Stroke::new(1.5f32, Color32::WHITE);
    for state in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        state.corner_radius = CornerRadius::same(7);
        state.bg_stroke = Stroke::new(1.0f32, c.line);
        state.fg_stroke.color = c.fg;
        state.weak_bg_fill = c.paper;
        state.bg_fill = c.paper;
        state.expansion = 0.;
    }
    v.widgets.hovered.weak_bg_fill = c.tint;
    v.widgets.hovered.bg_stroke.color = c.edge;
    v.widgets.active.bg_stroke.color = c.accent;
    v.widgets.active.weak_bg_fill = c.tint;
    v.hyperlink_color = c.accent;
    st.visuals = v;
    st.spacing.item_spacing = vec2(8., 7.);
    st.spacing.button_padding = vec2(11., 6.);
    st.spacing.interact_size.y = 32.;
    st.spacing.combo_height = 290.;
    st.text_styles.insert(TextStyle::Body, font(14., false));
    st.text_styles.insert(TextStyle::Button, font(13.5, true));
    ctx.set_theme(th);
    ctx.set_style_of(th, st);
}
pub fn draw(p: &Painter, at: Pos2, al: Align2, t: impl ToString, z: f32, c: Color32, b: bool) {
    p.text(at, al, t.to_string(), font(z, b), c);
}
pub fn left(p: &Painter, at: Pos2, t: impl ToString, z: f32, c: Color32, b: bool) {
    draw(p, at, Align2::LEFT_CENTER, t, z, c, b)
}
pub fn mid(p: &Painter, at: Pos2, t: impl ToString, z: f32, c: Color32, b: bool) {
    draw(p, at, Align2::CENTER_CENTER, t, z, c, b)
}
pub fn glyph(p: &Painter, at: Pos2, ch: char, z: f32, c: Color32) {
    if ch == '\u{e8b7}' {
        let pt = |x: f32, y: f32| at + vec2(x * z / 20., y * z / 20.);
        let path = vec![
            pt(-9., -6.),
            pt(-8., -7.),
            pt(-2., -7.),
            pt(1., -4.5),
            pt(8., -4.5),
            pt(9., -3.5),
            pt(9., 6.),
            pt(8., 7.),
            pt(-8., 7.),
            pt(-9., 6.),
            pt(-9., -6.),
        ];
        p.add(Shape::line(path, Stroke::new(1.35f32, c)));
        p.line_segment([pt(-9., -2.), pt(9., -2.)], Stroke::new(1.15f32, c));
        return;
    }
    p.text(
        at,
        Align2::CENTER_CENTER,
        ch,
        FontId::new(z, FontFamily::Name("icon".into())),
        c,
    );
}
pub fn line(p: &Painter, a: Pos2, b: Pos2, c: Color32) {
    p.line_segment([a, b], Stroke::new(1.0f32, c));
}
pub fn card(p: &Painter, r: Rect, c: Ink) {
    p.rect(
        r,
        13.,
        c.paper,
        Stroke::new(1.0f32, c.line),
        StrokeKind::Inside,
    );
}
pub fn at(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}
pub fn sub(ui: &mut Ui, r: Rect, id: impl std::hash::Hash, f: impl FnOnce(&mut Ui)) {
    ui.scope_builder(
        UiBuilder::new()
            .id_salt(id)
            .max_rect(r)
            .layout(Layout::top_down(Align::Min)),
        |ui| {
            ui.set_clip_rect(ui.clip_rect().intersect(r));
            f(ui);
        },
    );
}
pub fn hit(ui: &mut Ui, r: Rect, key: impl std::hash::Hash) -> Response {
    ui.interact(r, ui.id().with(key), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand)
}
pub fn ico(ui: &mut Ui, pt: Pos2, ch: char, hint: &str) -> bool {
    let c = colors(ui);
    let r = Rect::from_center_size(pt, vec2(30., 30.));
    let resp = hit(ui, r, (hint, pt.x as i32, pt.y as i32)).on_hover_text(hint);
    if resp.hovered() {
        ui.painter().rect_filled(r, 7., c.tint);
    }
    glyph(
        ui.painter(),
        pt,
        ch,
        15.,
        if resp.hovered() { c.accent } else { c.sub },
    );
    resp.clicked()
}
pub fn action(ui: &mut Ui, r: Rect, name: &str, ch: char, primary: bool, enabled: bool) -> bool {
    let c = colors(ui);
    let resp = if enabled {
        Some(hit(ui, r, (name, ch)))
    } else {
        None
    };
    let hover = resp.as_ref().is_some_and(|a| a.hovered() || a.has_focus());
    let p = ui.painter();
    let bg = if !enabled {
        c.line
    } else if primary {
        if hover {
            hex(0x5332dc)
        } else {
            c.solid
        }
    } else if hover {
        c.tint
    } else {
        c.paper
    };
    p.rect(
        r,
        8.,
        bg,
        if primary {
            Stroke::NONE
        } else {
            Stroke::new(1.0f32, if hover { c.edge } else { c.line })
        },
        StrokeKind::Inside,
    );
    let color = if !enabled {
        c.dim
    } else if primary {
        Color32::WHITE
    } else {
        c.fg
    };
    let center = r.center();
    let z = if r.height() >= 40. { 14.5 } else { 13.5 };
    let width = p
        .layout_no_wrap(name.to_owned(), font(z, true), color)
        .size()
        .x;
    if ch != ' ' {
        glyph(p, center - vec2(width * 0.5 + 6., 0.), ch, 15., color)
    }
    mid(
        p,
        center + vec2(if ch != ' ' { 11. } else { 0. }, -0.5),
        name,
        z,
        color,
        true,
    );
    resp.is_some_and(|a| a.clicked())
}
pub fn btn(ui: &mut Ui, name: &str, strong: bool) -> bool {
    let c = colors(ui);
    let mut b = Button::new(rt(
        name,
        13.5,
        if strong { Color32::WHITE } else { c.fg },
        true,
    ));
    if strong {
        b = b.fill(c.solid).stroke(Stroke::NONE)
    }
    ui.add(b)
        .on_hover_cursor(CursorIcon::PointingHand)
        .clicked()
}
pub fn fit(p: &Painter, t: &str, w: f32, z: f32, b: bool) -> String {
    let font = font(z, b);
    let mut x = t.to_string();
    if p.layout_no_wrap(x.clone(), font.clone(), Color32::WHITE)
        .size()
        .x
        <= w
    {
        return x;
    }
    let mut hi = x.chars().count();
    let mut lo = 0;
    while hi > lo {
        let n = (hi + lo + 1) / 2;
        let mut test = x.chars().take(n).collect::<String>();
        test.push('…');
        if p.layout_no_wrap(test, font.clone(), Color32::WHITE)
            .size()
            .x
            <= w
        {
            lo = n
        } else {
            hi = n - 1
        }
    }
    x = x.chars().take(lo).collect();
    x.push('…');
    x
}
pub fn bytes(n: u64) -> String {
    let mut x = n as f64;
    let mut i = 0;
    while x >= 1000. && i < 4 {
        x /= 1000.;
        i += 1
    }
    if i == 0 {
        format!("{n} B")
    } else {
        format!("{:.2} {}", x, ["B", "KB", "MB", "GB", "TB"][i])
    }
}
pub fn time(t: f64) -> String {
    let x = t as u64;
    if x >= 3600 {
        format!("{}:{:02}:{:02}", x / 3600, x / 60 % 60, x % 60)
    } else {
        format!("{}:{:02}", x / 60, x % 60)
    }
}
pub fn savings(a: u64, b: u64) -> String {
    if a == 0 || a == b {
        return "Same size".into();
    }
    format!(
        "{:.1}% {}",
        100. * (1. - b as f64 / a as f64).abs(),
        if b < a { "smaller" } else { "larger" }
    )
}
pub fn artwork(p: &Painter, center: Pos2, kind: usize, k: f32) {
    let pos = |x: f32, y: f32| center + vec2(x * k, y * k);
    let poly = |pts: &[(f32, f32)], fill| {
        p.add(Shape::convex_polygon(
            pts.iter().map(|(x, y)| pos(*x, *y)).collect(),
            fill,
            Stroke::NONE,
        ));
    };
    let slash = |x: f32, y: f32, dx: f32, dy: f32, d: f32, color| {
        p.line_segment([pos(x, y), pos(x + dx, y + dy)], Stroke::new(d * k, color));
    };
    let lilac = hex(0xb7a3ff);
    let mint = hex(0x46d9b9);
    p.add(Shape::ellipse_filled(
        pos(0., 41.),
        vec2(70., 5.) * k,
        Color32::from_rgba_unmultiplied(106, 66, 234, 26),
    ));
    for (x, y, r) in [
        (-79., 5., 4.),
        (78., -21., 6.),
        (70., 28., 3.),
        (-55., -40., 3.),
    ] {
        let col = if x > 0. { mint } else { lilac };
        poly(
            &[
                (x - r, y),
                (x - 1., y - 1.),
                (x, y - r),
                (x + 1., y - 1.),
                (x + r, y),
                (x + 1., y + 1.),
                (x, y + r),
                (x - 1., y + 1.),
            ],
            col,
        );
    }
    let tile = |x: f32, y: f32, angle: f32, a: Color32, b: Color32| {
        let mut mesh = Mesh::default();
        let rot = emath::Rot2::from_angle(angle);
        for (dx, dy, col) in [
            (-43., -30., a),
            (43., -30., a),
            (43., 30., b),
            (-43., 30., b),
        ] {
            mesh.colored_vertex(pos(x, y) + rot * vec2(dx * k, dy * k), col)
        }
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        p.add(Shape::mesh(mesh));
    };
    tile(-12., -1., -0.24, hex(0xb6f5e4), hex(0x41d5b8));
    tile(9., -4., 0.15, hex(0xcabaff), hex(0x8b67ff));
    p.rect_filled(
        Rect::from_center_size(pos(0., 3.), vec2(99., 67.) * k),
        10.,
        hex(0x6340e9),
    );
    p.rect_filled(
        Rect::from_center_size(pos(0., 0.), vec2(99., 65.) * k),
        9.,
        hex(0x8060ff),
    );
    let r = Rect::from_center_size(pos(0., 0.), vec2(83., 49.) * k);
    p.rect_filled(r, 5., hex(0x5839d6));
    let white = Color32::WHITE;
    match kind {
        0 => {
            for i in -3..=3 {
                for y in [-28., 28.] {
                    p.rect_filled(
                        Rect::from_center_size(pos(i as f32 * 11., y), vec2(5., 3.) * k),
                        1.,
                        hex(0xd2c9ff),
                    );
                }
            }
            poly(&[(-8., -14.), (16., 0.), (-8., 14.)], white);
        }
        1 => {
            for sign in [-1., 1.] {
                slash(-19. * sign, -7. * sign, 36. * sign, 0., 4., white);
                slash(16. * sign, -7. * sign, -7. * sign, -7. * sign, 4., white);
                slash(16. * sign, -7. * sign, -7. * sign, 7. * sign, 4., white);
            }
        }
        2 => {
            for (j, v) in [4., 10., 6., 16., 11., 5., 8.].iter().enumerate() {
                slash((j as f32 - 3.) * 7., -*v, 0., *v * 2., 3.5, white)
            }
        }
        _ => {
            for i in 0..3 {
                slash(
                    -21.,
                    -10. + i as f32 * 10.,
                    if i == 2 { 28. } else { 42. },
                    0.,
                    4.,
                    white,
                )
            }
        }
    }
    p.circle_filled(pos(43., 24.), 16. * k, hex(0x96f4d9));
    slash(36., 24., 14., 0., 2.6, hex(0x185a5b));
    slash(43., 17., 0., 14., 2.6, hex(0x185a5b));
}
