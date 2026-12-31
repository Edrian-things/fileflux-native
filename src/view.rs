use super::*;
use egui::*;
use look::*;
fn mci(cmd: &str) -> bool {
    let v = cmd.encode_utf16().chain(Some(0)).collect::<Vec<_>>();
    unsafe {
        windows_sys::Win32::Media::Multimedia::mciSendStringW(
            v.as_ptr(),
            std::ptr::null_mut(),
            0,
            std::ptr::null_mut(),
        ) == 0
    }
}
fn symbol(tool: &str) -> char {
    match tool {
        "compress" => '\u{e714}',
        "convert" => '\u{e8ab}',
        "extract" => '\u{e8d6}',
        _ => '\u{e720}',
    }
}
fn filebox(p: &Painter, center: Pos2, tool: &str, c: Ink) {
    let color = match tool {
        "compress" => c.accent,
        "convert" => hex(0x3a85dc),
        "extract" => hex(0xcd6a3a),
        _ => c.green,
    };
    p.rect_filled(
        Rect::from_center_size(center, vec2(40., 42.)),
        9.,
        color.gamma_multiply(0.12),
    );
    glyph(p, center, symbol(tool), 19., color);
}
fn detail(f: &Input) -> String {
    let mut parts = vec![bytes(f.size)];
    if f.video() {
        parts.push(format!("{} × {}", f.info["width"], f.info["height"]));
    }
    if n(&f.info["duration"]) > 0. {
        parts.push(time(n(&f.info["duration"])))
    }
    parts.join("   ·   ")
}
fn plain(ui: &mut Ui, at: Pos2, title: &str) -> bool {
    let c = colors(ui);
    let size = ui
        .painter()
        .layout_no_wrap(title.into(), font(13., true), c.accent)
        .size();
    let r = Rect::from_center_size(at - vec2(size.x / 2., 0.), size + vec2(4., 8.));
    let resp = hit(ui, r, title);
    mid(ui.painter(), r.center(), title, 13., c.accent, true);
    if resp.hovered() {
        line(ui.painter(), r.left_bottom(), r.right_bottom(), c.edge)
    }
    resp.clicked()
}
impl App {
    pub fn paint(&mut self, ctx: &Context) {
        let c = ink(ctx.style().visuals.dark_mode);
        CentralPanel::default()
            .frame(Frame::new().fill(c.bg))
            .show(ctx, |ui| {
                let screen = ui.max_rect();
                let sw = (screen.width() * 0.172).clamp(184., 218.);
                let pad = (screen.width() * 0.025).clamp(22., 38.);
                let side = at(0., 0., sw, screen.height());
                self.sidebar(ui, side);
                let area = at(
                    sw + pad,
                    0.,
                    screen.width() - sw - 2. * pad,
                    screen.height() - pad,
                );
                let small = area.height() < 695.;
                let y = if small { 79. } else { 95. };
                let p = ui.painter().clone();
                left(
                    &p,
                    pos2(area.left(), y / 2.),
                    TITLES[self.page],
                    if small { 26. } else { 29. },
                    c.fg,
                    true,
                );
                let main = Rect::from_min_max(pos2(area.left(), y), area.right_bottom());
                if self.page < 4 {
                    let rw = (main.width() * 0.357).clamp(316., 380.);
                    let options = at(main.right() - rw, y, rw, main.height());
                    let content = Rect::from_min_max(
                        main.left_top(),
                        pos2(options.left() - 20., main.bottom()),
                    );
                    let ids = self.indices();
                    if self.reading > 0 {
                        draw(
                            &p,
                            pos2(area.right(), y / 2.),
                            Align2::RIGHT_CENTER,
                            "Reading files…",
                            14.,
                            c.accent,
                            true,
                        )
                    } else if !ids.is_empty() {
                        if action(
                            ui,
                            at(area.right() - 241., (y - 38.) / 2., 110., 38.),
                            "Folder",
                            '\u{e8b7}',
                            false,
                            true,
                        ) {
                            self.pick(ctx, true)
                        }
                        if action(
                            ui,
                            at(area.right() - 119., (y - 38.) / 2., 119., 38.),
                            "Add files",
                            '\u{e710}',
                            true,
                            true,
                        ) {
                            self.pick(ctx, false)
                        }
                    } else {
                        let caption = match self.page {
                            0 => "MP4  /  MKV",
                            1 => "141 input formats",
                            2 => "23 audio formats",
                            _ => "Local Whisper",
                        };
                        draw(
                            &p,
                            pos2(area.right(), y / 2.),
                            Align2::RIGHT_CENTER,
                            caption,
                            13.,
                            c.sub,
                            true,
                        );
                    }
                    self.options(ui, options, &ids);
                    if self.page > 3 {
                        return;
                    }
                    if ids.is_empty() {
                        self.empty(ui, content)
                    } else {
                        self.queue(ui, content, &ids)
                    }
                } else {
                    if self.page != 6 {
                        sub(
                            ui,
                            at(main.right() - 242., (y - 36.) / 2., 242., 38.),
                            "search",
                            |ui| {
                                ui.add_sized(
                                    vec2(241., 35.),
                                    TextEdit::singleline(&mut self.query)
                                        .margin(vec2(10., 7.))
                                        .hint_text(if self.page == 4 {
                                            "Find an export"
                                        } else {
                                            "Search by extension"
                                        }),
                                );
                            },
                        );
                    }
                    card(&p, main, c);
                    sub(ui, main.shrink(20.), "main", |ui| {
                        ScrollArea::vertical()
                            .id_salt(self.page)
                            .auto_shrink([false, false])
                            .show(ui, |ui| match self.page {
                                4 => self.history_view(ui),
                                5 => self.formats(ui),
                                _ => self.settings(ui),
                            });
                    });
                }
            });
        if self.edit.is_some() {
            self.editor(ctx)
        }
        if self.close {
            Modal::new(Id::new("exit")).show(ctx, |ui| {
                ui.set_width(362.);
                txt(ui, "A conversion is in progress", 19., c.fg, true);
                label(
                    ui,
                    "Keep FileFlux open to finish. You can minimize the window while it works.",
                );
                ui.horizontal(|ui| {
                    if btn(ui, "Keep working", true) {
                        self.close = false
                    }
                    if btn(ui, "Cancel remaining jobs", false) {
                        for j in &mut self.jobs {
                            j.cancel()
                        }
                        self.close = false;
                    }
                });
            });
        }
        if let Some(key) = self.forget.clone() {
            Modal::new(Id::new("forget")).show(ctx, |ui| {
                ui.set_width(340.);
                txt(ui, "Remove from History?", 18., c.fg, true);
                label(ui, "The original and exported files will stay on disk.");
                ui.horizontal(|ui| {
                    if btn(ui, "Keep", false) {
                        self.forget = None
                    }
                    if btn(ui, "Remove entry", true) {
                        self.history.retain(|r| r.key != key);
                        self.save_history();
                        self.forget = None;
                    }
                });
            });
        }
        if let Some(message) = self
            .save_error
            .clone()
            .or_else(|| self.notice.as_ref().map(|x| x.0.clone()))
        {
            if self.save_error.is_none()
                && self
                    .notice
                    .as_ref()
                    .is_some_and(|x| x.1.elapsed() > Duration::from_secs(7))
            {
                self.notice = None
            } else {
                Area::new(Id::new("notice"))
                    .anchor(Align2::CENTER_BOTTOM, [0., -24.])
                    .order(Order::Foreground)
                    .show(ctx, |ui| {
                        Frame::new()
                            .fill(hex(0x292942))
                            .corner_radius(9)
                            .inner_margin(12)
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.set_max_width(575.);
                                    txt(ui, message, 14., Color32::WHITE, true);
                                    if ui.small_button("OK").clicked() {
                                        self.notice = None;
                                        self.save_error = None;
                                    }
                                });
                            });
                    });
                ctx.request_repaint_after(Duration::from_secs(1));
            }
        }
    }
    fn sidebar(&mut self, ui: &mut Ui, r: Rect) {
        let c = colors(ui);
        let p = ui.painter().clone();
        p.rect_filled(r, 0., c.paper);
        line(&p, r.right_top(), r.right_bottom(), c.line);
        p.image(
            self.logo.id(),
            at(21., 27., 35., 35.),
            at(0., 0., 1., 1.),
            Color32::WHITE,
        );
        left(&p, pos2(66., 42.), "FileFlux", 24., c.fg, true);
        left(&p, pos2(23., 109.), "TOOLS", 11., c.dim, true);
        left(&p, pos2(23., 359.), "LIBRARY", 11., c.dim, true);
        for i in 0..7 {
            let y = match i {
                0..=3 => 129. + i as f32 * 48.,
                4 | 5 => 379. + (i - 4) as f32 * 48.,
                _ => r.bottom() - 75.,
            };
            let row = at(12., y, r.width() - 24., 42.);
            let resp = hit(ui, row, ("nav", i));
            let selected = i == self.page;
            if resp.clicked() {
                self.page = i;
                self.query.clear()
            }
            if selected || resp.hovered() {
                p.rect_filled(row, 9., if selected { c.tint } else { c.bg });
            }
            let color = if selected { c.accent } else { c.sub };
            let point = row.left_center();
            let code = match i {
                4 => '\u{e81c}',
                5 => '\u{e8fd}',
                6 => '\u{e713}',
                _ => symbol(TOOLS[i]),
            };
            glyph(&p, point + vec2(22., 0.), code, 17., color);
            left(
                &p,
                point + vec2(43., -1.),
                TITLES[i],
                14.,
                if selected { c.accent } else { c.fg },
                selected,
            );
            if i < 4
                && self
                    .jobs
                    .iter()
                    .any(|j| j.busy() && j.plan["tool"] == TOOLS[i])
            {
                p.circle_filled(row.right_center() - vec2(10., 0.), 3., c.green);
            }
        }
        line(
            &p,
            pos2(21., r.bottom() - 91.),
            pos2(r.right() - 21., r.bottom() - 91.),
            c.line,
        );
        p.circle_filled(pos2(32., r.bottom() - 21.), 3.5, c.green);
        left(
            &p,
            pos2(45., r.bottom() - 22.),
            "Local processing",
            12.,
            c.dim,
            false,
        );
    }
    fn indices(&self) -> Vec<usize> {
        self.jobs
            .iter()
            .enumerate()
            .filter(|(_, x)| x.plan["tool"] == TOOLS[self.page])
            .map(|(i, _)| i)
            .collect()
    }
    fn empty(&mut self, ui: &mut Ui, r: Rect) {
        let c = colors(ui);
        let p = ui.painter().clone();
        let h = (r.height() * 0.63).clamp(323., 500.);
        let top = at(r.left(), r.top(), r.width(), h);
        card(&p, top, c);
        let z = top.shrink(12.);
        let hover = ui.input(|i| !i.raw.hovered_files.is_empty());
        if hit(ui, z, "dropzone").clicked() {
            self.pick(ui.ctx(), false)
        }
        p.rect_filled(z, 10., if hover { c.tint } else { c.drop });
        let corners = [
            z.left_top(),
            z.right_top(),
            z.right_bottom(),
            z.left_bottom(),
            z.left_top(),
        ];
        p.extend(Shape::dashed_line(
            &corners,
            Stroke::new(
                if hover { 2.0f32 } else { 1.25f32 },
                if hover { c.accent } else { c.edge },
            ),
            6.,
            5.,
        ));
        let m = z.center();
        let k = (h / 410.).clamp(0.79, 1.18);
        artwork(&p, m - vec2(0., 65. * k), self.page, k);
        let label = if hover {
            "Release to add files"
        } else {
            [
                "Drop videos here",
                "Drop files here",
                "Drop a video or audio file",
                "Drop a recording here",
            ][self.page]
        };
        mid(&p, m + vec2(0., 19. * k), label, 22., c.fg, true);
        mid(
            &p,
            m + vec2(0., 49. * k),
            [
                "MP4, MOV, MKV, WebM and more",
                "Documents, images, audio, video and more",
                "Choose a track and export just the audio",
                "Turn speech into text or timed subtitles",
            ][self.page],
            13.5,
            c.sub,
            false,
        );
        let y = m.y + 80. * k;
        if action(
            ui,
            at(m.x - 143., y, 149., 42.),
            "Choose files",
            '\u{e898}',
            true,
            true,
        ) {
            self.pick(ui.ctx(), false)
        }
        if action(
            ui,
            at(m.x + 16., y, 127., 42.),
            "Add folder",
            '\u{e8b7}',
            false,
            true,
        ) {
            self.pick(ui.ctx(), true)
        }
        let recent = Rect::from_min_max(top.left_bottom() + vec2(0., 18.), r.right_bottom());
        card(&p, recent, c);
        left(
            &p,
            recent.left_top() + vec2(19., 26.),
            "Recent exports",
            16.,
            c.fg,
            true,
        );
        if plain(ui, recent.right_top() + vec2(-19., 26.), "View history") {
            self.page = 4;
            self.query.clear()
        }
        let body = Rect::from_min_max(
            recent.left_top() + vec2(1., 51.),
            recent.right_bottom() - vec2(1., 1.),
        );
        line(&p, body.left_top(), body.right_top(), c.line);
        if self.history.is_empty() {
            let pt = body.center() - vec2(0., 3.);
            glyph(&p, pt - vec2(0., 20.), '\u{e8b7}', 23., c.dim);
            mid(
                &p,
                pt + vec2(0., 16.),
                "Your finished files will appear here",
                13.5,
                c.dim,
                false,
            );
        } else {
            let count = ((body.height() / 57.).floor() as usize).clamp(1, 4);
            for (i, item) in self.history.iter().take(count).enumerate() {
                let row = at(
                    body.left() + 14.,
                    body.top() + i as f32 * body.height() / count as f32,
                    body.width() - 28.,
                    body.height() / count as f32,
                );
                let pt = row.left_center();
                filebox(&p, pt + vec2(24., 0.), s(&item.plan["tool"]), c);
                left(
                    &p,
                    pt + vec2(56., -10.),
                    fit(&p, &filename(item), row.width() - 99., 13.5, true),
                    13.5,
                    c.fg,
                    true,
                );
                left(
                    &p,
                    pt + vec2(56., 10.),
                    format!("{}   ·   {}", bytes(item.bytes), item.date),
                    12.,
                    c.sub,
                    false,
                );
                if ico(
                    ui,
                    row.right_center() - vec2(11., 0.),
                    '\u{e8b7}',
                    "Show in folder",
                ) {
                    reveal(&item.out)
                }
            }
        }
    }

    fn options(&mut self, ui: &mut Ui, r: Rect, ids: &[usize]) {
        let c = colors(ui);
        let p = ui.painter().clone();
        card(&p, r, c);
        let inside = r.shrink(19.);
        let chosen = ids
            .iter()
            .copied()
            .find(|&i| {
                self.jobs[i].key == self.selected[self.page]
                    && self.jobs[i].editable()
                    && self.jobs[i].extra.is_null()
            })
            .or_else(|| {
                ids.iter()
                    .copied()
                    .find(|&i| self.jobs[i].editable() && self.jobs[i].extra.is_null())
            });
        let ready = ids
            .iter()
            .filter(|&&i| self.jobs[i].editable() && self.jobs[i].extra.is_null())
            .count();
        left(
            &p,
            inside.left_top() + vec2(0., 9.),
            "Output settings",
            17.,
            c.fg,
            true,
        );
        let mut apply = false;
        if ready > 1 {
            apply = plain(ui, inside.right_top() + vec2(0., 10.), "Apply to all")
        }
        let mut top = inside.top() + 39.;
        if let Some(i) = chosen {
            self.selected[self.page] = self.jobs[i].key.clone();
            left(
                &p,
                pos2(inside.left(), top - 2.),
                fit(
                    &p,
                    &self.jobs[i].input.name,
                    inside.width() - 8.,
                    12.5,
                    false,
                ),
                12.5,
                c.sub,
                false,
            );
            top += 19.;
        }
        let sep = inside.bottom() - 127.;
        let form = Rect::from_min_max(pos2(inside.left(), top), pos2(inside.right(), sep - 7.));
        sub(ui, form, "opts", |ui| {
            ScrollArea::vertical().id_salt((self.page,chosen)).auto_shrink([false,false]).show(ui,|ui|{
 ui.set_width(ui.available_width()-2.);
 if let Some(i)=chosen{
 let j=&mut self.jobs[i];
 controls::form(ui,&mut j.plan,&mut j.gpu,Some(&j.input));
 if self.page==0 && j.plan["preset"]=="target"{
 let target=(n(&j.plan["megabytes"])*1e6) as u64;
 if target<j.input.size{txt(ui,format!("Target   ·   {}",savings(j.input.size,target)),12.5,c.green,true)}
 }
 }else if self.page==0{
 controls::form(ui,&mut self.draft,&mut self.gpu,None);
 }else{
 match self.page{
 1=>{label(ui,"Choose a file to see its compatible formats.");ui.add_space(8.);if btn(ui,"Browse formats",false){self.page=5;self.query.clear()}},
 2=>{let old=self.prefs.clone();controls::audio_defaults(ui,&mut self.prefs);if self.prefs!=old{self.save_settings()}label(ui,"Track, trimming and normalization appear when you add a recording.");},
 _=>{let old=self.prefs.clone();controls::speech_defaults(ui,&mut self.prefs);if self.prefs!=old{self.save_settings()}label(ui,"Whisper runs locally during transcription.")}
 }
 }
 });
        });
        if self.page > 3 {
            return;
        }
        if apply {
            if let Some(i) = chosen {
                let plan = self.jobs[i].plan.clone();
                let gpu = self.jobs[i].gpu;
                let mut count = 0;
                for &ix in ids {
                    let j = &mut self.jobs[ix];
                    if j.editable()
                        && j.extra.is_null()
                        && j.input
                            .options(TOOLS[self.page])
                            .contains(&s(&plan["target"]))
                    {
                        j.plan = plan.clone();
                        j.gpu = gpu;
                        count += 1;
                    }
                }
                self.notice(format!("Applied to {count} of {ready} compatible files."));
            }
        }
        line(
            &p,
            pos2(inside.left(), sep),
            pos2(inside.right(), sep),
            c.line,
        );
        left(
            &p,
            pos2(inside.left(), sep + 19.),
            "Save to",
            12.5,
            c.sub,
            true,
        );
        if plain(ui, pos2(inside.right(), sep + 19.), "Change") {
            self.choose_folder(ui.ctx())
        }
        let select = at(inside.left(), sep + 35., inside.width(), 32.);
        let resp = hit(ui, select, "destination").on_hover_text(self.dest.display().to_string());
        if resp.hovered() {
            p.rect_filled(select, 6., c.bg);
        }
        glyph(
            &p,
            select.left_center() + vec2(9., 0.),
            '\u{e8b7}',
            15.,
            c.sub,
        );
        let foldername = self
            .dest
            .file_name()
            .unwrap_or(self.dest.as_os_str())
            .to_string_lossy();
        let path = if self.dest == self.base.join("Exports") {
            "FileFlux Native  /  Exports".into()
        } else {
            foldername.to_string()
        };
        left(
            &p,
            select.left_center() + vec2(26., 0.),
            fit(&p, &path, select.width() - 48., 13.5, true),
            13.5,
            c.fg,
            true,
        );
        glyph(
            &p,
            select.right_center() - vec2(8., 0.),
            '\u{e8a7}',
            12.,
            c.dim,
        );
        if resp.clicked() {
            if let Err(e) = fs::create_dir_all(&self.dest) {
                self.notice(e.to_string())
            } else {
                folder(&self.dest)
            }
        }
        let mut name = VERBS[self.page].to_owned();
        if ready > 0 {
            name += &format!(" {ready} file{}", if ready == 1 { "" } else { "s" })
        }
        let enabled = ready > 0 && self.reading == 0;
        if action(
            ui,
            at(inside.left(), inside.bottom() - 45., inside.width(), 45.),
            &name,
            '\u{e768}',
            true,
            enabled,
        ) {
            self.enqueue();
            ui.ctx().request_repaint()
        }
    }
    fn queue(&mut self, ui: &mut Ui, r: Rect, ids: &[usize]) {
        let c = colors(ui);
        let p = ui.painter().clone();
        card(&p, r, c);
        let done = ids
            .iter()
            .filter(|&&i| self.jobs[i].extra["zip"].is_null() && self.jobs[i].result.is_some())
            .copied()
            .collect::<Vec<_>>();
        let busy = ids.iter().any(|&i| self.jobs[i].busy());
        let all = ids.len();
        left(
            &p,
            r.left_top() + vec2(18., 27.),
            format!("Queue   {all}"),
            16.,
            c.fg,
            true,
        );
        if !busy && plain(ui, r.right_top() + vec2(-18., 27.), "Clear list") {
            let page = self.page;
            self.jobs.retain(|j| j.plan["tool"] != TOOLS[page]);
            return;
        }
        if busy && plain(ui, r.right_top() + vec2(-18., 27.), "Cancel all") {
            for &ix in ids {
                self.jobs[ix].cancel()
            }
        }
        let body = Rect::from_min_max(
            r.left_top() + vec2(9., 53.),
            r.right_bottom() - vec2(9., 59.),
        );
        let mut remove = None;
        let mut review = None;
        let mut again = None;
        sub(ui, body, "queue", |ui| {
            ScrollArea::vertical()
                .id_salt(self.page)
                .auto_shrink([false, false])
                .show_rows(ui, 98., ids.len(), |ui, rows| {
                    for idx in rows {
                        let i = ids[idx];
                        let j = &mut self.jobs[i];
                        let (row, _) = ui.allocate_exact_size(
                            vec2(ui.available_width() - 2., 98.),
                            Sense::hover(),
                        );
                        let p = ui.painter().clone();
                        let enabled = j.editable() && j.extra.is_null();
                        let active = enabled && self.selected[self.page] == j.key;
                        let mut slider = row;
                        slider.max.x -= 105.;
                        let resp = if enabled {
                            Some(
                                hit(ui, slider, &j.key)
                                    .on_hover_text("Edit settings for this file"),
                            )
                        } else {
                            None
                        };
                        if resp.as_ref().is_some_and(|r| r.clicked()) {
                            self.selected[self.page] = j.key.clone()
                        }
                        p.rect(
                            row,
                            9.,
                            if active {
                                c.drop
                            } else if resp.is_some_and(|r| r.hovered()) {
                                c.bg
                            } else {
                                c.paper
                            },
                            Stroke::new(1.0f32, if active { c.edge } else { c.line }),
                            StrokeKind::Inside,
                        );
                        let lt = row.left_top();
                        let rx = row.right() - 20.;
                        filebox(&p, lt + vec2(34., 33.), TOOLS[self.page], c);
                        let right = if j.result.is_some() { 125. } else { 41. };
                        left(
                            &p,
                            lt + vec2(65., 22.),
                            fit(&p, &j.input.name, row.width() - right - 74., 14., true),
                            14.,
                            c.fg,
                            true,
                        );
                        let description = if j.extra["zip"].is_array() {
                            "ZIP archive".into()
                        } else {
                            format!(
                                "{}    →    {}",
                                detail(&j.input),
                                s(&j.plan["target"]).to_uppercase()
                            )
                        };
                        left(
                            &p,
                            lt + vec2(65., 43.),
                            fit(&p, &description, row.width() - 112., 12.5, false),
                            12.5,
                            c.sub,
                            false,
                        );
                        if let Some(res) = &j.result {
                            if ico(ui, pos2(rx - 93., lt.y + 23.), '\u{e8b7}', "Show in folder") {
                                reveal(&res.out)
                            }
                            if ico(ui, pos2(rx - 62., lt.y + 23.), '\u{e74e}', "Save a copy") {
                                again = Some((res.clone(), 0))
                            }
                            if self.page == 3 && j.extra["zip"].is_null() {
                                if ico(
                                    ui,
                                    pos2(rx - 31., lt.y + 23.),
                                    '\u{e70f}',
                                    "Review transcript",
                                ) {
                                    review = Some(res.clone())
                                }
                            } else if ico(
                                ui,
                                pos2(rx - 31., lt.y + 23.),
                                '\u{e72c}',
                                "Use result in Convert",
                            ) {
                                again = Some((res.clone(), 1))
                            }
                            let note = if self.page == 0 && j.extra.is_null() {
                                format!(
                                    "{}   ·   {}   ·   {:.1}s",
                                    bytes(res.bytes),
                                    savings(j.input.size, res.bytes),
                                    res.seconds
                                )
                            } else {
                                format!(
                                    "Saved   ·   {}   ·   {:.1}s",
                                    bytes(res.bytes),
                                    res.seconds
                                )
                            };
                            glyph(&p, lt + vec2(22., 75.), '\u{e73e}', 14., c.green);
                            left(
                                &p,
                                lt + vec2(39., 74.),
                                note,
                                13.,
                                if res.bytes > j.input.size && self.page == 0 {
                                    c.sub
                                } else {
                                    c.green
                                },
                                true,
                            );
                        } else {
                            let running = j.status == Status::Running;
                            let text = match j.status {
                                Status::Running => format!(
                                    "{}   ·   {:.0}%    ·    {}",
                                    j.message,
                                    j.progress,
                                    time(j.since.elapsed().as_secs_f64())
                                ),
                                Status::Ready if self.page == 0 => format!(
                                    "{}    ·    {}",
                                    match s(&j.plan["preset"]) {
                                        "balanced" => "Balanced".to_string(),
                                        "high" => "Higher quality".into(),
                                        "small" => "Smaller file".into(),
                                        _ => format!("{} MB", j.plan["megabytes"]),
                                    },
                                    if j.gpu {
                                        "Intel Quick Sync"
                                    } else if j.plan["codec"] == "hevc" {
                                        "H.265"
                                    } else {
                                        "H.264"
                                    }
                                ),
                                _ => j.message.clone(),
                            };
                            let pt = lt + vec2(16., if running { 68. } else { 74. });
                            let col = if j.status == Status::Failed {
                                c.red
                            } else {
                                c.accent
                            };
                            left(
                                &p,
                                pt,
                                fit(&p, &text, row.width() - 36., 13., true),
                                13.,
                                col,
                                true,
                            );
                            if j.status == Status::Failed {
                                ui.interact(
                                    at(pt.x, pt.y - 10., row.width() - 36., 20.),
                                    ui.id().with(("err", idx)),
                                    Sense::hover(),
                                )
                                .on_hover_text(&text);
                            }
                            if running {
                                let bar =
                                    at(row.left() + 15., row.bottom() - 14., row.width() - 30., 5.);
                                p.rect_filled(bar, 3., c.line);
                                p.rect_filled(
                                    Rect::from_min_size(
                                        bar.min,
                                        vec2(bar.width() * j.progress.clamp(0., 100.) / 100., 5.),
                                    ),
                                    3.,
                                    c.solid,
                                );
                            }
                        }
                        if j.busy() {
                            if ico(ui, pos2(rx, lt.y + 23.), '\u{e71a}', "Cancel job") {
                                j.cancel()
                            }
                        } else if ico(ui, pos2(rx, lt.y + 23.), '\u{e711}', "Remove from queue") {
                            remove = Some(i)
                        }
                    }
                });
        });
        if let Some(i) = remove {
            self.jobs.remove(i);
            return;
        }
        if let Some(r) = review {
            self.review(&r)
        }
        if let Some((r, a)) = again {
            if a == 0 {
                self.copy(ui.ctx(), &r)
            } else {
                self.add(ui.ctx(), 1, vec![r.out], None)
            }
        }
        let foot = at(r.left() + 18., r.bottom() - 54., r.width() - 36., 54.);
        line(&p, foot.left_top(), foot.right_top(), c.line);
        left(
            &p,
            foot.left_center(),
            format!("{} of {all} complete", done.len()),
            13.,
            c.sub,
            false,
        );
        if done.len() > 1 && plain(ui, foot.right_center(), "Save as ZIP") {
            let records = done
                .iter()
                .filter_map(|&ix| self.jobs[ix].result.as_ref())
                .collect::<Vec<_>>();
            let first = records[0].clone();
            let req = json!({"zip":records.iter().map(|r|&r.out).collect::<Vec<_>>()});
            self.extra(&first, req);
            ui.ctx().request_repaint()
        }
    }

    fn history_view(&mut self, ui: &mut Ui) {
        let c = colors(ui);
        let q = self.query.to_lowercase();
        let found = self
            .history
            .iter()
            .filter(|r| {
                format!("{} {} {}", r.input.name, filename(r), s(&r.plan["tool"]))
                    .to_lowercase()
                    .contains(&q)
            })
            .cloned()
            .collect::<Vec<_>>();
        if found.is_empty() {
            txt(ui, "No exports to show", 17., c.fg, true);
            label(
                ui,
                "Completed files from FileFlux Native will be listed here.",
            );
            return;
        }
        let total: u64 = found.iter().map(|r| r.bytes).sum();
        txt(
            ui,
            format!("{} exports    ·    {}", found.len(), bytes(total)),
            15.,
            c.fg,
            true,
        );
        ui.add_space(6.);
        for r in found {
            ui.push_id(&r.key, |ui| {
                let (row, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 86.), Sense::hover());
                let p = ui.painter().clone();
                let lt = row.left_top();
                let w = row.width();
                let right = row.right();
                line(&p, lt, row.right_top(), c.line);
                filebox(&p, lt + vec2(22., 43.), s(&r.plan["tool"]), c);
                left(
                    &p,
                    lt + vec2(58., 23.),
                    fit(&p, &filename(&r), w - 354., 14.5, true),
                    14.5,
                    c.fg,
                    true,
                );
                let msg = if r.plan["tool"] == "compress" {
                    format!(
                        "{} → {}   ·   {}",
                        bytes(r.input.size),
                        bytes(r.bytes),
                        savings(r.input.size, r.bytes)
                    )
                } else {
                    bytes(r.bytes)
                };
                left(
                    &p,
                    lt + vec2(58., 45.),
                    format!("{msg}   ·   {:.1}s", r.seconds),
                    13.,
                    c.sub,
                    false,
                );
                left(&p, lt + vec2(58., 65.), &r.date, 12., c.dim, false);
                let y = lt.y + 43.;
                if ico(ui, pos2(right - 18., y), '\u{e711}', "Forget history entry") {
                    self.forget = Some(r.key.clone())
                }
                if ico(ui, pos2(right - 55., y), '\u{e8b7}', "Show in folder") {
                    reveal(&r.out)
                }
                if ico(ui, pos2(right - 92., y), '\u{e74e}', "Save a copy") {
                    self.copy(ui.ctx(), &r)
                }
                if ico(
                    ui,
                    pos2(right - 129., y),
                    '\u{e72c}',
                    "Repeat with original settings",
                ) {
                    let kind = TOOLS.iter().position(|&t| r.plan["tool"] == t).unwrap_or(1);
                    self.add(
                        ui.ctx(),
                        kind,
                        vec![r.input.src.clone()],
                        Some((r.plan.clone(), r.gpu)),
                    );
                }
                if r.plan["tool"] == "transcribe"
                    && ico(ui, pos2(right - 166., y), '\u{e70f}', "Review transcript")
                {
                    self.review(&r)
                }
                sub(ui, at(right - 284., y - 18., 95., 39.), "reuse", |ui| {
                    ui.menu_button("Use again", |ui| {
                        for (title, path) in
                            [("Exported file", &r.out), ("Original file", &r.input.src)]
                        {
                            ui.menu_button(title, |ui| {
                                for (idx, t) in TITLES.iter().take(4).enumerate() {
                                    if ui.button(*t).clicked() {
                                        self.add(ui.ctx(), idx, vec![path.to_owned()], None);
                                        ui.close_menu()
                                    }
                                }
                            });
                        }
                    });
                });
            });
        }
    }
    fn settings(&mut self, ui: &mut Ui) {
        let c = colors(ui);
        let old = self.prefs.clone();
        ui.columns(2,|cols|{
 let u=&mut cols[0];u.set_width((u.available_width()-36.).min(396.));
 txt(u,"Workspace",18.,c.fg,true);u.add_space(5.);
 controls::check(u,&mut self.prefs,"dark","Dark theme");
 controls::check(u,&mut self.prefs,"parallel","Process two lightweight files together");
 label(u,"Audio, subtitles and small image jobs can run in pairs.");
 controls::check(u,&mut self.prefs,"pairs","Compress two H.264 videos together");
 label(u,"Uses more CPU. Up to 1080p, with at least 4 GB free RAM and 12 logical processors. Target size, HEVC, GPU and Whisper run individually.");
 u.add_space(16.);txt(u,"Export folder",15.,c.fg,true);label(u,self.dest.display());
 u.horizontal(|ui|{if btn(ui,"Change",false){self.choose_folder(ui.ctx())}
 if btn(ui,"Open folder",false){if fs::create_dir_all(&self.dest).is_ok(){folder(&self.dest)}}});
 u.add_space(15.);txt(u,"FileFlux Native  1.0",14.,c.fg,true);
 label(u,"Local processing. Keep source files in place until the queue finishes. History remembers paths, so repeating a job needs the original.");
 label(u,"Use the CPU profiles for the same compression settings as FileFlux. Intel Quick Sync is optional.");
 let u=&mut cols[1];u.set_width((u.available_width()-24.).min(396.));txt(u,"Defaults for new files",18.,c.fg,true);
 controls::settings(u,&mut self.prefs);
 });
        if old != self.prefs {
            if old["dark"] != self.prefs["dark"] {
                look::theme(ui.ctx(), yes(&self.prefs["dark"]))
            }
            if old["preset"] != self.prefs["preset"] {
                self.draft["preset"] = self.prefs["preset"].clone()
            }
            self.save_settings();
        }
    }
    fn formats(&self, ui: &mut Ui) {
        let c = colors(ui);
        let q = self.query.trim().trim_start_matches('.').to_lowercase();
        txt(ui, "Input formats", 17., c.fg, true);
        label(ui,"Select a file type to see available outputs. Some options depend on the tracks or contents.");
        for group in [
            "Video",
            "Audio",
            "Images",
            "Documents",
            "Spreadsheets",
            "Presentations",
            "Data",
            "Subtitles",
            "Fonts",
            "Archives",
        ] {
            let items: Vec<_> = cfg()["group"]
                .as_object()
                .unwrap()
                .iter()
                .filter(|(k, g)| {
                    *g == group && (k.contains(&q) || group.to_lowercase().contains(&q))
                })
                .collect();
            if items.is_empty() {
                continue;
            }
            ui.add_space(7.);
            txt(ui, group, 15., c.accent, true);
            for (ext, _) in items {
                ui.collapsing(ext.to_uppercase(), |ui| {
                    label(ui, list(&cfg()["routes"][ext]).join("    ").to_uppercase())
                });
            }
        }
    }
    fn editor(&mut self, ctx: &Context) {
        let mut edit = self.edit.take().unwrap();
        let preview = self.review_path(&edit.rec.key).join("preview.mp3");
        let mut close = false;
        let mut export = false;
        Modal::new(Id::new("edit")).show(ctx, |ui| {
            ui.set_width(720.);
            let c = colors(ui);
            txt(ui, "Review transcript", 20., c.fg, true);
            label(ui, &edit.rec.input.name);
            if preview.exists() {
                label(ui, "Click a time to listen to that line.")
            }
            ScrollArea::vertical()
                .max_height((ctx.screen_rect().height() - 245.).min(520.))
                .show(ui, |ui| {
                    if let Some(rows) = edit.data["segments"].as_array_mut() {
                        for (i, segment) in rows.iter_mut().enumerate() {
                            ui.push_id(i, |ui| {
                                ui.horizontal(|ui| {
                                    let start = n(&segment["start"]);
                                    let offset = n(&edit.rec.plan["start"]);
                                    if ui
                                        .add_enabled(preview.exists(), Button::new(time(start)))
                                        .clicked()
                                    {
                                        mci("close fluxreview");
                                        let opened = mci(&format!(
                                            "open \"{}\" type mpegvideo alias fluxreview",
                                            preview.display()
                                        ));
                                        if !opened
                                            || !mci(&format!(
                                                "play fluxreview from {} to {}",
                                                ((start - offset) * 1000.) as i64,
                                                ((n(&segment["end"]) - offset) * 1000.) as i64
                                            ))
                                        {
                                            self.notice("Cannot play this segment.")
                                        }
                                    }
                                    let mut line = s(&segment["text"]).to_owned();
                                    if ui
                                        .add(
                                            TextEdit::multiline(&mut line)
                                                .desired_rows(1)
                                                .desired_width(f32::INFINITY),
                                        )
                                        .changed()
                                    {
                                        segment["text"] = json!(line)
                                    }
                                });
                            });
                        }
                    }
                });
            ui.separator();
            ui.horizontal(|ui| {
                if btn(ui, "Close", false) {
                    close = true
                }
                if btn(ui, "Stop audio", false) {
                    mci("close fluxreview");
                }
                if btn(ui, "Save edits", false) {
                    if let Err(e) = save(
                        &self.review_path(&edit.rec.key).join("speech.json"),
                        &edit.data,
                    ) {
                        self.notice(e.to_string())
                    } else {
                        self.notice("Review saved. Export to create a revised file.")
                    }
                }
                ComboBox::from_id_salt("export")
                    .selected_text(edit.target.to_uppercase())
                    .show_ui(ui, |ui| {
                        for t in list(&cfg()["exports"]) {
                            ui.selectable_value(&mut edit.target, t.to_string(), t.to_uppercase());
                        }
                    });
                if btn(ui, "Export copy", true) {
                    export = true;
                    close = true
                }
            });
        });
        if export {
            self.extra(&edit.rec, json!({"export":edit.data,"target":edit.target}));
            ctx.request_repaint();
        }
        if close {
            mci("close fluxreview");
        } else {
            self.edit = Some(edit)
        }
    }
}
fn filename(r: &Record) -> String {
    r.out
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}
