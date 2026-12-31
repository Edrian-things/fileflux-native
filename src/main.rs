#![windows_subsystem = "windows"]
mod controls;
mod engine;
mod look;
#[cfg(test)]
mod tests;
mod view;
use egui::{vec2, Context, ViewportBuilder, ViewportCommand};
use engine::*;
use serde_json::{json, Value as V};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::Ordering,
        mpsc::{channel, Receiver, Sender},
    },
    thread,
    time::{Duration, Instant},
};

const TOOLS: [&str; 4] = ["compress", "convert", "extract", "transcribe"];
const TITLES: [&str; 7] = [
    "Compress video",
    "Convert files",
    "Extract audio",
    "Transcribe",
    "History",
    "Formats",
    "Settings",
];
const VERBS: [&str; 4] = ["Compress", "Convert", "Extract", "Transcribe"];

fn defaults() -> V {
    json!({"audio":"mp3","export":"txt","preset":"balanced","lang":"auto","model":"medium","bitrate":192,"dark":false,"parallel":true,"pairs":false})
}
fn folder(p: &Path) {
    let _ = quiet("explorer.exe").arg(p).spawn();
}
fn reveal(p: &Path) {
    let _ = quiet("explorer.exe")
        .raw_arg(format!("/select,\"{}\"", p.display()))
        .spawn();
}
use std::os::windows::process::CommandExt;

#[derive(PartialEq, Eq, Clone, Copy)]
enum Status {
    Ready,
    Waiting,
    Running,
    Failed,
    Done,
    Canceled,
}
struct Job {
    key: String,
    input: Input,
    plan: V,
    gpu: bool,
    status: Status,
    extra: V,
    result: Option<Record>,
    dest: PathBuf,
    stop: Stop,
    progress: f32,
    message: String,
    since: Instant,
    light: bool,
}
impl Job {
    fn new(input: Input, plan: V, gpu: bool) -> Self {
        Self {
            key: id(),
            input,
            plan,
            gpu,
            status: Status::Ready,
            extra: V::Null,
            result: None,
            dest: PathBuf::new(),
            stop: Stop::default(),
            progress: 0.,
            message: "Ready".into(),
            since: Instant::now(),
            light: false,
        }
    }
    fn editable(&self) -> bool {
        matches!(
            self.status,
            Status::Ready | Status::Failed | Status::Canceled
        )
    }
    fn busy(&self) -> bool {
        matches!(self.status, Status::Waiting | Status::Running)
    }
    fn task(&self, base: &Path) -> Task {
        Task {
            input: self.input.clone(),
            plan: self.plan.clone(),
            gpu: self.gpu,
            dest: self.dest.clone(),
            base: base.to_owned(),
            extra: self.extra.clone(),
        }
    }
    fn cancel(&mut self) {
        if self.status == Status::Waiting {
            self.status = Status::Canceled;
            self.message = "Canceled".into()
        } else if self.status == Status::Running {
            self.stop.store(true, Ordering::Release);
            self.message = "Canceling".into()
        }
    }
}
enum Msg {
    Loaded(usize, Input, Option<(V, bool)>),
    End,
    Error(String),
    Update(String, f32, String),
    Finished(String, Result<Record, String>),
    Picked(usize, Vec<PathBuf>),
    Destination(PathBuf),
    Notice(String),
}
struct Edit {
    data: V,
    rec: Record,
    target: String,
}
struct App {
    base: PathBuf,
    dest: PathBuf,
    prefs: V,
    jobs: Vec<Job>,
    history: Vec<Record>,
    page: usize,
    selected: [String; 4],
    draft: V,
    gpu: bool,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    reading: usize,
    notice: Option<(String, Instant)>,
    query: String,
    edit: Option<Edit>,
    close: bool,
    logo: egui::TextureHandle,
    qa: bool,
    frame: usize,
    shot: usize,
    save_error: Option<String>,
    unreadable: bool,
    forget: Option<String>,
}
fn icon() -> image::RgbaImage {
    image::load_from_memory_with_format(
        include_bytes!("../media/FileFlux.ico"),
        image::ImageFormat::Ico,
    )
    .unwrap()
    .into_rgba8()
}
impl App {
    fn new(ctx: &Context, base: PathBuf, qa: bool) -> Self {
        let (tx, rx) = channel();
        let mut prefs = defaults();
        let mut error = None;
        if let Err(e) = fs::create_dir_all(&base) {
            error = Some(format!("Cannot open local storage. {e}"))
        }
        if let Ok(data) = fs::read(base.join("settings.json")) {
            if let Ok(V::Object(v)) = serde_json::from_slice(&data) {
                for (k, x) in v {
                    prefs[k] = x
                }
            }
        }
        let mut unreadable = false;
        let history = match fs::read(base.join("history.json")) {
            Ok(bytes) => serde_json::from_slice::<Vec<Record>>(&bytes).unwrap_or_else(|_| {
                error = Some("Cannot read History. Your file has been preserved.".into());
                unreadable = true;
                vec![]
            }),
            Err(e) => {
                if e.kind() != std::io::ErrorKind::NotFound {
                    unreadable = true;
                    error = Some(e.to_string())
                }
                vec![]
            }
        };
        let dest = prefs["dest"]
            .as_str()
            .map(PathBuf::from)
            .unwrap_or_else(|| base.join("Exports"));
        let mut draft = cfg()["default"].clone();
        draft["preset"] = prefs["preset"].clone();
        look::theme(ctx, yes(&prefs["dark"]));
        let im = icon();
        let logo = ctx.load_texture(
            "logo",
            egui::ColorImage::from_rgba_unmultiplied(
                [im.width() as usize, im.height() as usize],
                &im,
            ),
            Default::default(),
        );
        Self {
            base,
            dest,
            prefs,
            jobs: vec![],
            history,
            page: 0,
            selected: Default::default(),
            draft,
            gpu: false,
            tx,
            rx,
            reading: 0,
            notice: None,
            query: String::new(),
            edit: None,
            close: false,
            logo,
            qa,
            frame: 0,
            shot: 0,
            save_error: error,
            unreadable,
            forget: None,
        }
    }
    fn notice(&mut self, msg: impl Into<String>) {
        self.notice = Some((msg.into(), Instant::now()))
    }
    fn save_settings(&mut self) {
        self.prefs["dest"] = json!(self.dest);
        if let Err(e) = save(&self.base.join("settings.json"), &self.prefs) {
            self.save_error = Some(format!("Cannot save preferences. {e}"))
        }
    }
    fn save_history(&mut self) {
        if !self.unreadable {
            if let Err(e) = save(&self.base.join("history.json"), &self.history) {
                self.save_error = Some(format!("Export saved. Cannot write History. {e}"))
            }
        }
    }
    fn pick(&self, ctx: &Context, dir: bool) {
        let page = self.page;
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        thread::spawn(move || {
            let mut dlg = rfd::FileDialog::new();
            if !dir && page != 1 {
                let mut ext: Vec<&str> = cfg()["group"]
                    .as_object()
                    .unwrap()
                    .iter()
                    .filter(|(_, v)| *v == "Video" || (page != 0 && *v == "Audio"))
                    .map(|(s, _)| s.as_str())
                    .collect();
                ext.sort();
                dlg = dlg
                    .add_filter(
                        if page == 0 {
                            "Video"
                        } else {
                            "Audio and video"
                        },
                        &ext,
                    )
                    .add_filter("All files", &["*"]);
            }
            let paths = if dir {
                dlg.pick_folder().map(|p| vec![p])
            } else {
                dlg.pick_files()
            };
            if let Some(v) = paths {
                let _ = tx.send(Msg::Picked(page, v));
                ctx.request_repaint()
            }
        });
    }
    fn choose_folder(&self, ctx: &Context) {
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        let dest = self.dest.clone();
        thread::spawn(move || {
            if let Some(p) = rfd::FileDialog::new()
                .set_directory(dest)
                .set_title("Choose export folder")
                .pick_folder()
            {
                let _ = tx.send(Msg::Destination(p));
                ctx.request_repaint()
            }
        });
    }
    fn add(&mut self, ctx: &Context, page: usize, paths: Vec<PathBuf>, repeat: Option<(V, bool)>) {
        if paths.is_empty() {
            return;
        }
        self.reading += 1;
        self.page = page.min(3);
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        let tool = page.min(3);
        thread::spawn(move || {
            let mut files = vec![];
            for path in paths {
                if path.is_dir() {
                    match fs::read_dir(path) {
                        Ok(it) => {
                            let mut group: Vec<_> = it
                                .flatten()
                                .map(|e| e.path())
                                .filter(|p| p.is_file())
                                .collect();
                            group.sort();
                            files.extend(group)
                        }
                        Err(e) => {
                            let _ = tx.send(Msg::Error(e.to_string()));
                        }
                    }
                } else {
                    files.push(path)
                }
            }
            if files.is_empty() {
                let _ = tx.send(Msg::Error("No files found in this folder.".into()));
            }
            let mut skipped = 0;
            let mut err = String::new();
            for path in files {
                match read(path) {
                    Ok(f) if !f.options(TOOLS[tool]).is_empty() => {
                        if tx.send(Msg::Loaded(tool, f, repeat.clone())).is_err() {
                            return;
                        }
                        ctx.request_repaint()
                    }
                    Ok(_) => {
                        skipped += 1;
                        err = if tool == 0 {
                            "A video track is required."
                        } else {
                            "An audio track is required."
                        }
                        .into()
                    }
                    Err(e) => {
                        skipped += 1;
                        err = e.to_string()
                    }
                }
            }
            if skipped > 0 {
                let _ = tx.send(Msg::Error(format!("{skipped} skipped. {err}")));
            }
            let _ = tx.send(Msg::End);
            ctx.request_repaint();
        });
    }
    fn insert(&mut self, page: usize, input: Input, repeat: Option<(V, bool)>) {
        let (mut plan, gpu) = match repeat {
            Some(x) => x,
            None => {
                let Ok(mut p) = input.plan(TOOLS[page], &self.prefs) else {
                    return;
                };
                if page == 0 {
                    let mb = p["megabytes"].clone();
                    p = self.draft.clone();
                    if p["preset"] != "target" {
                        p["megabytes"] = mb
                    }
                }
                (p, page == 0 && self.gpu)
            }
        };
        if !input.options(TOOLS[page]).contains(&s(&plan["target"])) {
            self.notice("Output no longer available for this file.");
            return;
        }
        plan["tool"] = json!(TOOLS[page]);
        let j = Job::new(input, plan, gpu);
        if !self
            .jobs
            .iter()
            .any(|x| x.editable() && x.plan["tool"] == TOOLS[page])
        {
            self.selected[page] = j.key.clone()
        }
        self.jobs.push(j);
    }
    fn enqueue(&mut self) {
        if self.page >= 4 {
            return;
        }
        for j in &mut self.jobs {
            if j.plan["tool"] == TOOLS[self.page] && j.editable() && j.extra.is_null() {
                j.stop = Stop::default();
                j.dest = self.dest.clone();
                j.status = Status::Waiting;
                j.progress = 0.;
                j.message = "Queued".into();
            }
        }
    }
    fn process(&mut self, ctx: &Context) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                Msg::Loaded(page, f, repeat) => self.insert(page, f, repeat),
                Msg::Picked(p, files) => self.add(ctx, p, files, None),
                Msg::Destination(path) => {
                    self.dest = path;
                    self.save_settings()
                }
                Msg::End => self.reading = self.reading.saturating_sub(1),
                Msg::Notice(s) | Msg::Error(s) => self.notice(s),
                Msg::Update(key, p, label) => {
                    if let Some(j) = self.jobs.iter_mut().find(|j| j.key == key) {
                        j.progress = p;
                        j.message = label
                    }
                }
                Msg::Finished(key, result) => {
                    if let Some(j) = self.jobs.iter_mut().find(|j| j.key == key) {
                        match result {
                            Ok(r) => {
                                j.result = Some(r.clone());
                                j.status = Status::Done;
                                j.progress = 100.;
                                j.message = "Complete".into();
                                if !j.extra["zip"].is_array() {
                                    self.history.insert(0, r);
                                    self.save_history();
                                }
                            }
                            Err(e) => {
                                j.status = if j.stop.load(Ordering::Acquire) {
                                    Status::Canceled
                                } else {
                                    Status::Failed
                                };
                                j.progress = 0.;
                                j.message = e.clone();
                                self.notice(e)
                            }
                        }
                    }
                }
            }
        }
        loop {
            let count = self
                .jobs
                .iter()
                .filter(|j| j.status == Status::Running)
                .count();
            if count >= 2 {
                break;
            }
            let first = self.jobs.iter().find(|j| j.status == Status::Running);
            let allow_light = first.is_some_and(|j| j.light) && yes(&self.prefs["parallel"]);
            let allow_video =
                yes(&self.prefs["pairs"]) && first.is_some_and(|j| j.task(&self.base).can_pair());
            let Some(j) = self.jobs.iter_mut().find(|j| j.status == Status::Waiting) else {
                break;
            };
            let task = j.task(&self.base);
            j.light = task.light();
            if count > 0
                && !((allow_light && j.light)
                    || (allow_video && task.can_pair() && available_for_pair()))
            {
                break;
            }
            j.status = Status::Running;
            j.since = Instant::now();
            j.message = "Starting".into();
            let key = j.key.clone();
            let stop = j.stop.clone();
            let tx = self.tx.clone();
            let ctx = ctx.clone();
            thread::spawn(move || {
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    run(&task, &stop, &|p, label| {
                        let _ = tx.send(Msg::Update(key.clone(), p, label.into()));
                        ctx.request_repaint();
                    })
                }))
                .map_err(|_| "Worker interrupted".to_string())
                .and_then(|r| r.map_err(|e| format!("{e:#}")));
                let _ = tx.send(Msg::Finished(key, result));
                ctx.request_repaint();
            });
        }
        if self.jobs.iter().any(Job::busy) || self.reading > 0 {
            ctx.request_repaint_after(Duration::from_millis(250))
        }
    }
    fn review_path(&self, key: &str) -> PathBuf {
        self.base.join("Reviews").join(key)
    }
    fn review(&mut self, r: &Record) {
        let data = fs::read(self.review_path(&r.key).join("speech.json"))
            .ok()
            .and_then(|v| serde_json::from_slice::<V>(&v).ok());
        if let Some(v) = data {
            self.edit = Some(Edit {
                data: v,
                rec: r.clone(),
                target: s(&r.plan["target"]).into(),
            })
        } else {
            self.notice("Transcript details are unavailable. The export is unchanged.")
        }
    }
    fn extra(&mut self, r: &Record, data: V) {
        let mut j = Job::new(r.input.clone(), r.plan.clone(), false);
        if data["target"].is_string() {
            j.plan["target"] = data["target"].clone()
        }
        if data["zip"].is_array() {
            j.input.name = "Batch archive".into();
            j.plan["target"] = json!("zip");
        }
        j.extra = data;
        j.dest = self.dest.clone();
        j.status = Status::Waiting;
        j.message = "Queued".into();
        self.page = TOOLS.iter().position(|&t| j.plan["tool"] == t).unwrap_or(0);
        self.selected[self.page] = j.key.clone();
        self.jobs.push(j)
    }
    fn copy(&self, ctx: &Context, r: &Record) {
        let path = r.out.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        thread::spawn(move || {
            if let Some(dest) = rfd::FileDialog::new()
                .set_title("Save a copy")
                .set_file_name(path.file_name().unwrap_or_default().to_string_lossy())
                .save_file()
            {
                let result = (|| -> anyhow::Result<()> {
                    let mut f = fs::File::open(&path)?;
                    let mut to = fs::File::create_new(&dest).map_err(|e| {
                        if e.kind() == std::io::ErrorKind::AlreadyExists {
                            anyhow::anyhow!("Choose an unused filename to keep both copies.")
                        } else {
                            e.into()
                        }
                    })?;
                    std::io::copy(&mut f, &mut to)?;
                    to.sync_all()?;
                    Ok(())
                })();
                let _ = tx.send(Msg::Notice(
                    result
                        .err()
                        .map_or("Copy saved.".to_string(), |e| e.to_string()),
                ));
                ctx.request_repaint()
            }
        });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if ctx.input(|i| i.viewport().close_requested()) && self.jobs.iter().any(Job::busy) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.close = true;
        }
        self.process(ctx);
        if self.edit.is_none() && !self.close && self.forget.is_none() {
            let drop = ctx.input(|i| {
                i.raw
                    .dropped_files
                    .iter()
                    .filter_map(|f| f.path.clone())
                    .collect::<Vec<_>>()
            });
            if !drop.is_empty() {
                self.add(ctx, if self.page < 4 { self.page } else { 1 }, drop, None)
            }
            if self.page < 4
                && ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::O))
            {
                self.pick(ctx, false)
            }
            if self.page < 4
                && !ctx.wants_keyboard_input()
                && ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::Enter))
                && self.reading == 0
            {
                self.enqueue();
                ctx.request_repaint()
            }
        }
        self.paint(ctx);
        if self.qa {
            self.capture(ctx)
        }
    }
}
impl App {
    fn capture(&mut self, ctx: &Context) {
        let mut done = false;
        ctx.input(|i| {
            for evt in &i.events {
                if let egui::Event::Screenshot { image, .. } = evt {
                    let bytes = image
                        .pixels
                        .iter()
                        .flat_map(|p| p.to_array())
                        .collect::<Vec<_>>();
                    let _ = image::save_buffer(
                        self.base.join(format!("screen{}.png", self.shot)),
                        &bytes,
                        image.width() as u32,
                        image.height() as u32,
                        image::ColorType::Rgba8,
                    );
                    done = true;
                }
            }
        });
        if done {
            self.shot += 1;
            self.frame = 0;
            match self.shot {
                1 => {
                    let f = read(root().join("qa/Motion test.mp4")).unwrap();
                    self.insert(0, f.clone(), None);
                    self.insert(0, f, None);
                }
                2 => {
                    self.enqueue();
                }
                3 => {
                    self.page = 4;
                }
                4 => {
                    self.page = 6;
                    look::theme(ctx, true);
                    self.prefs["dark"] = json!(true);
                }
                5 => {
                    self.page = 2;
                    self.insert(2, read(root().join("qa/voice.wav")).unwrap(), None)
                }
                _ => ctx.send_viewport_cmd(ViewportCommand::Close),
            }
        }
        if self.shot != 2 || !self.jobs.iter().any(Job::busy) {
            self.frame += 1;
            if self.frame % 6 == 0 {
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()))
            }
        }
        ctx.request_repaint_after(Duration::from_millis(40));
    }
}
fn main() -> eframe::Result {
    let im = icon();
    let logo = egui::IconData {
        width: im.width(),
        height: im.height(),
        rgba: im.into_raw(),
    };
    let args = std::env::args_os().skip(1).collect::<Vec<_>>();
    let qa = args.iter().any(|a| a == "--qa");
    let small = args.iter().any(|a| a == "--small");
    let base = if qa {
        root()
            .join(if small { "qa/small" } else { "qa/normal" })
            .join(id())
    } else {
        home()
    };
    let _guard = match instance(&base) {
        Ok(f) => f,
        Err(e) if e.raw_os_error() == Some(32) => return Ok(()),
        Err(e) => return Err(eframe::Error::AppCreation(Box::new(e))),
    };
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title("FileFlux Native")
            .with_icon(logo)
            .with_drag_and_drop(true)
            .with_inner_size(if small {
                vec2(1020., 646.)
            } else {
                vec2(1240., 780.)
            })
            .with_min_inner_size(vec2(1020., 646.)),
        ..Default::default()
    };
    eframe::run_native(
        "FileFlux Native",
        options,
        Box::new(move |cc| {
            let mut app = App::new(&cc.egui_ctx, base, qa);
            if !qa {
                let files = args
                    .into_iter()
                    .map(PathBuf::from)
                    .filter(|p| p.is_file())
                    .collect::<Vec<_>>();
                if !files.is_empty() {
                    app.add(&cc.egui_ctx, 0, files, None)
                }
            }
            Ok(Box::new(app))
        }),
    )
}
