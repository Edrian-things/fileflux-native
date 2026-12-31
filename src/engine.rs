use anyhow::{bail, ensure, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as V};
use std::{
    env,
    fs::{self, File},
    io::{BufRead, BufReader, Read, Write},
    os::windows::{ffi::OsStrExt, fs::OpenOptionsExt, io::AsRawHandle, process::CommandExt},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, OnceLock,
    },
    thread,
    time::{Duration, Instant, SystemTime},
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE},
    Storage::FileSystem::{GetDiskFreeSpaceExW, MoveFileW},
    System::JobObjects::*,
};
pub type Stop = Arc<AtomicBool>;
pub type Report<'a> = dyn Fn(f32, &str) + Sync + 'a;

pub fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}
pub fn home() -> PathBuf {
    PathBuf::from(env::var_os("LOCALAPPDATA").unwrap()).join("FileFluxNative")
}
pub fn cfg() -> &'static V {
    static CFG: OnceLock<V> = OnceLock::new();
    CFG.get_or_init(|| serde_json::from_str(include_str!("../media/formats.json")).unwrap())
}
pub fn s(v: &V) -> &str {
    v.as_str().unwrap_or("")
}
pub fn n(v: &V) -> f64 {
    v.as_f64().unwrap_or(0.)
}
pub fn yes(v: &V) -> bool {
    v.as_bool().unwrap_or(false)
}
pub fn list(v: &V) -> Vec<&str> {
    v.as_array().into_iter().flatten().map(s).collect()
}
pub fn has(k: &str, t: &str) -> bool {
    cfg()[k].as_array().unwrap().iter().any(|x| x == t)
}
pub fn id() -> String {
    format!(
        "{:x}-{:x}",
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
        std::process::id()
    )
}
pub fn save(path: &Path, v: &impl Serialize) -> Result<()> {
    let tmp = path.with_extension(format!("{}.tmp", id()));
    let mut f = File::create_new(&tmp)?;
    f.write_all(&serde_json::to_vec(v)?)?;
    f.sync_all()?;
    drop(f);
    fs::rename(tmp, path)?;
    Ok(())
}
pub fn wide(p: &Path) -> Vec<u16> {
    p.as_os_str().encode_wide().chain(Some(0)).collect()
}
pub fn free(p: &Path) -> u64 {
    let mut b = 0;
    unsafe {
        GetDiskFreeSpaceExW(
            wide(p).as_ptr(),
            &mut b,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        );
    }
    b
}
pub fn quiet(p: impl AsRef<Path>) -> Command {
    let mut c = Command::new(p.as_ref());
    c.creation_flags(0x08000000).stdin(Stdio::null());
    c
}
fn binaries() -> PathBuf {
    PathBuf::from(r"C:\ProgramData\chocolatey\lib\ffmpeg\tools\ffmpeg\bin")
}
fn ffbin(name: &str) -> PathBuf {
    let b = binaries().join(format!("{name}.exe"));
    if b.exists() {
        b
    } else {
        format!("{name}.exe").into()
    }
}
pub fn python() -> Command {
    let mut c = quiet(root().join(r".venv\Scripts\python.exe"));
    c.args(["-I", "-B", "-X", "utf8"])
        .arg(root().join("task.py"))
        .env("HF_HUB_OFFLINE", "1")
        .env("FILEFLUX_DATA", home())
        .env(
            "PATH",
            format!(
                "{};{}",
                binaries().display(),
                env::var("PATH").unwrap_or_default()
            ),
        );
    c
}
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Input {
    pub src: PathBuf,
    pub name: String,
    pub size: u64,
    pub mtime: SystemTime,
    pub ext: String,
    pub info: V,
}
impl Input {
    pub fn group(&self) -> &str {
        s(&cfg()["group"][&self.ext])
    }
    pub fn tracks(&self) -> usize {
        self.info["tracks"].as_array().map_or(0, Vec::len)
    }
    pub fn video(&self) -> bool {
        !s(&self.info["video"]).is_empty()
    }
    pub fn options(&self, tool: &str) -> Vec<&'static str> {
        match tool {
            "compress" => {
                if self.video() {
                    vec!["mp4", "mkv"]
                } else {
                    vec![]
                }
            }
            "extract" | "transcribe" => {
                if self.tracks() == 0 {
                    vec![]
                } else {
                    list(
                        &cfg()[if tool == "extract" {
                            "audio"
                        } else {
                            "exports"
                        }],
                    )
                }
            }
            _ => {
                let x = &cfg()["routes"][&self.ext];
                list(if x.is_array() { x } else { &cfg()["archives"] })
                    .into_iter()
                    .filter(|t| {
                        (!has("audio", t) || self.tracks() > 0)
                            && (!matches!(*t, "otf" | "ttf") || self.info["outline"] == *t)
                            && (self.group() != "Video"
                                || self.video()
                                || has("audio", t)
                                || has("archives", t))
                    })
                    .collect()
            }
        }
    }
    pub fn plan(&self, tool: &str, prefs: &V) -> Result<V> {
        let opts = self.options(tool);
        ensure!(
            !opts.is_empty(),
            if tool == "compress" {
                "Choose a file with a video track."
            } else {
                "Choose a file with an audio track."
            }
        );
        let audio = s(&prefs["audio"]);
        let best = match tool {
            "compress" => "mp4",
            "extract" => audio,
            "transcribe" => s(&prefs["export"]),
            _ => match self.ext.as_str() {
                "pdf" => "docx",
                "webp" => "png",
                "gif" => "mp4",
                "mp4" => "mp3",
                "xlsx" | "json" => "csv",
                "srt" => "vtt",
                "zip" => "7z",
                _ => match self.group() {
                    "Documents" | "Presentations" => "pdf",
                    "Spreadsheets" => "xlsx",
                    "Audio" => audio,
                    "Video" => "mp4",
                    "Images" => "jpg",
                    "Data" => "json",
                    "Subtitles" => "srt",
                    "Fonts" => "woff2",
                    _ => "zip",
                },
            },
        };
        let mut p = cfg()["default"].clone();
        p["tool"] = json!(tool);
        p["target"] = json!(if opts.contains(&best) { best } else { opts[0] });
        for k in ["bitrate", "preset", "lang", "model"] {
            if !prefs[k].is_null() {
                p[k] = prefs[k].clone()
            }
        }
        p["megabytes"] = json!(((self.size as f64 / 20000.).round() / 100.).clamp(0.01, 25.));
        Ok(p)
    }
    pub fn guard(&self) -> Result<File> {
        let f = File::options()
            .read(true)
            .share_mode(1)
            .open(&self.src)
            .context(
                "Cannot read the source. Keep the file in place and finish recording first.",
            )?;
        let m = f.metadata()?;
        ensure!(
            m.len() == self.size && m.modified()? == self.mtime,
            "The source has changed. Add it again to refresh its details."
        );
        Ok(f)
    }
}
fn probe(src: &Path) -> Result<V> {
    let mut child = quiet(ffbin("ffprobe"))
        .args(["-v", "error"])
        .args(list(&cfg()["input"]))
        .args(["-show_streams", "-show_format", "-of", "json"])
        .arg(src)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .context("FFprobe unavailable")?;
    let stream = child.stdout.take().unwrap();
    let reader = thread::spawn(move || {
        let mut bytes = vec![];
        stream
            .take(16 * 1024 * 1024)
            .read_to_end(&mut bytes)
            .map(|_| bytes)
    });
    let start = Instant::now();
    let status = loop {
        if let Some(st) = child.try_wait()? {
            break st;
        }
        if start.elapsed() > Duration::from_secs(60) {
            let _ = child.kill();
            let _ = child.wait();
            bail!("Reading the file took too long. Check the recording.")
        }
        thread::sleep(Duration::from_millis(3));
    };
    let payload = reader
        .join()
        .map_err(|_| anyhow::anyhow!("Cannot read metadata"))??;
    ensure!(
        status.success(),
        "Cannot read this media file. Check the format or finish recording."
    );
    let raw: V = serde_json::from_slice(&payload)?;
    let mut info = json!({"tracks":[],"duration":0});
    let mut audio = vec![];
    for st in raw["streams"].as_array().context("Missing media tracks")? {
        if st["codec_type"] == "audio" {
            audio.push(json!({"codec":st["codec_name"],"channels":st["channels"].as_u64().unwrap_or(1),"rate":st["sample_rate"],"title":s(&st["tags"]["title"])}))
        }
        if st["codec_type"] == "video"
            && info["video"].is_null()
            && st["disposition"]["attached_pic"] != 1
        {
            let (mut w, mut h) = (st["width"].clone(), st["height"].clone());
            if st["side_data_list"]
                .as_array()
                .is_some_and(|xs| xs.iter().any(|x| n(&x["rotation"]) % 180. != 0.))
            {
                std::mem::swap(&mut w, &mut h)
            }
            let fps = s(&st["avg_frame_rate"])
                .split_once('/')
                .and_then(|(a, b)| Some(a.parse::<f64>().ok()? / b.parse::<f64>().ok()?))
                .unwrap_or(0.);
            info["video"] = st["codec_name"].clone();
            info["width"] = w;
            info["height"] = h;
            info["fps"] = json!(fps);
            info["duration"] = json!(s(&st["duration"]).parse::<f64>().unwrap_or(0.));
        }
    }
    ensure!(
        !audio.is_empty() || !info["video"].is_null(),
        "No playable tracks found."
    );
    info["tracks"] = json!(audio);
    if let Ok(d) = s(&raw["format"]["duration"]).parse::<f64>() {
        info["duration"] = json!(d)
    }
    Ok(info)
}
pub fn read(src: PathBuf) -> Result<Input> {
    ensure!(src.is_absolute() && src.is_file(), "Choose a local file.");
    let name = src
        .file_name()
        .context("No filename")?
        .to_string_lossy()
        .into_owned();
    let mut ext = src
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    if ext.len() > 12 || ext.is_empty() || !ext.bytes().all(|b| b.is_ascii_alphanumeric()) {
        ext = "bin".into()
    }
    let f = File::options()
        .read(true)
        .share_mode(1)
        .open(&src)
        .context("File in use or unavailable")?;
    let meta = f.metadata()?;
    ensure!(meta.len() > 0, "The selected file is empty.");
    let info = match s(&cfg()["group"][&ext]) {
        "Video" | "Audio" => probe(&src)?,
        "Fonts" => {
            let mut x = [0; 8];
            (&f).read_exact(&mut x)?;
            json!({"outline":if &x[4..]==b"OTTO"||&x[..4]==b"OTTO"{"otf"}else{"ttf"}})
        }
        _ => json!({}),
    };
    Ok(Input {
        src,
        name,
        size: meta.len(),
        mtime: meta.modified()?,
        ext,
        info,
    })
}
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Record {
    pub input: Input,
    pub plan: V,
    pub gpu: bool,
    pub out: PathBuf,
    pub bytes: u64,
    pub seconds: f64,
    pub date: String,
    pub key: String,
}
#[derive(Clone)]
pub struct Task {
    pub input: Input,
    pub plan: V,
    pub gpu: bool,
    pub dest: PathBuf,
    pub base: PathBuf,
    pub extra: V,
}
impl Task {
    pub fn can_pair(&self) -> bool {
        let w = n(&self.input.info["width"]);
        let h = n(&self.input.info["height"]);
        self.extra.is_null()
            && self.plan["tool"] == "compress"
            && !self.gpu
            && self.plan["codec"] == "h264"
            && self.plan["preset"] != "target"
            && w > 0.
            && h > 0.
            && w.max(h) <= 1920.
            && w.min(h) <= 1080.
    }
    pub fn light(&self) -> bool {
        let t = s(&self.plan["target"]);
        self.extra.is_null()
            && self.plan["tool"] != "transcribe"
            && (has("audio", t)
                || (self.input.group() == "Images"
                    && has("images", t)
                    && self.input.size < 8_000_000
                    && !matches!(self.input.ext.as_str(), "gif" | "apng" | "webp"))
                || self.input.group() == "Subtitles")
    }
}

// Closing the Windows job terminates only the worker and its own child processes.
struct Group(HANDLE);
impl Drop for Group {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
impl Group {
    fn attach(child: &mut Child) -> Result<Self> {
        unsafe {
            let h = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if h.is_null() {
                return Err(std::io::Error::last_os_error().into());
            }
            let group = Group(h);
            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            if SetInformationJobObject(
                h,
                JobObjectExtendedLimitInformation,
                &info as *const _ as *const std::ffi::c_void,
                std::mem::size_of_val(&info) as u32,
            ) == 0
                || AssignProcessToJobObject(h, child.as_raw_handle()) == 0
            {
                return Err(std::io::Error::last_os_error().into());
            }
            Ok(group)
        }
    }
}
fn execute(
    mut c: Command,
    work: &Path,
    payload: Option<&V>,
    stop: &Stop,
    report: &Report,
    range: (f32, f32, f64, &str),
) -> Result<Option<PathBuf>> {
    ensure!(!stop.load(Ordering::Relaxed), "Canceled");
    let log = work.join("worker.log");
    if payload.is_some() {
        c.stdin(Stdio::piped());
    }
    let mut proc = c
        .current_dir(work)
        .stdout(Stdio::piped())
        .stderr(File::create(&log)?)
        .spawn()
        .context("Cannot start the conversion tool")?;
    let group = match Group::attach(&mut proc) {
        Ok(g) => g,
        Err(e) => {
            let _ = proc.kill();
            let _ = proc.wait();
            return Err(e);
        }
    };
    let (base, span, secs, label) = range;
    report(base, label);
    let out = proc.stdout.take().unwrap();
    let result = thread::scope(|scope| -> Result<Option<PathBuf>> {
        let reader = scope.spawn(move || {
            let mut error = None;
            let mut file = None;
            for line in BufReader::new(out).split(b'\n').map_while(Result::ok) {
                let text = String::from_utf8_lossy(&line);
                let text = text.trim_end();
                if let Some(time) = text
                    .strip_prefix("out_time_us=")
                    .and_then(|s| s.parse::<f64>().ok())
                {
                    if secs > 0. {
                        report(
                            base + span * (time / 1e6 / secs).clamp(0., 1.) as f32,
                            label,
                        )
                    }
                } else if let Some(evt) = text
                    .strip_prefix("FLUX ")
                    .and_then(|t| serde_json::from_str::<V>(t).ok())
                {
                    if let Some(msg) = evt["error"].as_str() {
                        error = Some(msg.to_owned())
                    }
                    if let Some(r) = evt["result"].as_str() {
                        file = Some(PathBuf::from(r))
                    }
                    report(n(&evt["progress"]) as f32, s(&evt["stage"]));
                }
            }
            (file, error)
        });
        if let Some(data) = payload {
            if let Some(mut w) = proc.stdin.take() {
                let _ = w.write_all(&serde_json::to_vec(data)?);
            }
        }
        let status = loop {
            if let Some(status) = proc.try_wait()? {
                break status;
            }
            if stop.load(Ordering::Acquire) {
                unsafe {
                    TerminateJobObject(group.0, 1);
                }
                let _ = proc.wait();
                bail!("Canceled")
            }
            thread::sleep(Duration::from_millis(28));
        };
        let (file, err) = reader
            .join()
            .map_err(|_| anyhow::anyhow!("Worker monitor exited"))?;
        if let Some(e) = err {
            bail!("{e}")
        }
        if !status.success() {
            let mut data = Vec::new();
            File::open(log)?.take(1600).read_to_end(&mut data)?;
            let detail = String::from_utf8_lossy(&data)
                .trim()
                .chars()
                .take(360)
                .collect::<String>();
            bail!("{} failed. {detail}", label)
        }
        Ok(file)
    });
    drop(group);
    result
}

fn compress(task: &Task, work: &Path, stop: &Stop, report: &Report) -> Result<PathBuf> {
    let p = &task.plan;
    let src = &task.input;
    let target = s(&p["target"]);
    let mode = s(&p["preset"]);
    let seconds = n(&src.info["duration"]);
    ensure!(
        src.video() && matches!(target, "mp4" | "mkv"),
        "Choose MP4 or MKV for a video."
    );
    let two = mode == "target";
    let hevc = !two && p["codec"] == "hevc";
    ensure!(
        !task.gpu || (!two && !hevc),
        "Intel Quick Sync requires H.264 and a quality preset."
    );
    let codec = if task.gpu {
        "h264_qsv"
    } else if hevc {
        "libx265"
    } else {
        "libx264"
    };
    let audio = !yes(&p["mute"]) && src.tracks() > 0;
    let ar = if mode == "small" { 96 } else { 128 };
    let short = p["resolution"].as_u64().unwrap_or(0);
    let fps = p["fps"].as_u64().unwrap_or(0);
    let mut vf = if fps > 0 {
        format!("fps={fps},")
    } else {
        String::new()
    };
    vf += &if short == 0 {
        "scale=trunc(iw/2)*2:trunc(ih/2)*2".to_string()
    } else {
        format!("scale='if(gte(iw,ih),-2,trunc(min(iw,{short})/2)*2)':'if(gte(iw,ih),trunc(min(ih,{short})/2)*2,-2)'")
    };
    vf += ",setsar=1";
    let file = work.join(format!("result.{target}"));
    let mut rate = 0;
    if two {
        let mb = n(&p["megabytes"]);
        ensure!(
            mb > 0. && mb <= 500000. && mb * 1e6 < (src.size as f64),
            "Choose a target smaller than the original file."
        );
        ensure!(seconds > 0., "Cannot measure the video duration.");
        rate = (mb * 8000. * 0.963 / seconds) as i64 - if audio { ar } else { 0 };
        ensure!(
            rate >= 50,
            "Target too small. Increase the size or remove audio."
        );
    }
    for pass in if two { 1..=2 } else { 2..=2 } {
        let mut c = quiet(ffbin("ffmpeg"));
        c.args(list(&cfg()["ff"]))
            .args(list(&cfg()["input"]))
            .arg("-i")
            .arg(&src.src)
            .args([
                "-map",
                "0:V:0",
                "-map_metadata",
                "-1",
                "-vf",
                &vf,
                "-pix_fmt",
                if task.gpu { "nv12" } else { "yuv420p" },
                "-c:v",
                codec,
                "-threads",
                "6",
                "-preset",
                if task.gpu { "medium" } else { "veryfast" },
            ]);
        if hevc {
            c.args(["-x265-params", "pools=4:log-level=error", "-tag:v", "hvc1"]);
        }
        if two {
            c.args([
                "-b:v",
                &format!("{rate}k"),
                "-passlogfile",
                "pass",
                "-pass",
                &pass.to_string(),
            ]);
        } else {
            let crf = match mode {
                "high" => "21",
                "balanced" => "26",
                "small" => "32",
                _ => bail!("Choose a compression preset."),
            };
            c.args([if task.gpu { "-global_quality" } else { "-crf" }, crf]);
        }
        if pass == 1 {
            c.args(["-an", "-f", "null", "nul"]);
        } else {
            if audio {
                c.args([
                    "-map",
                    "0:a:0",
                    "-c:a",
                    "aac",
                    "-ac",
                    "2",
                    "-ar",
                    "48000",
                    "-b:a",
                    &format!("{ar}k"),
                ]);
            } else {
                c.arg("-an");
            }
            if target == "mp4" {
                c.args(["-movflags", "+faststart"]);
            }
            c.arg(&file);
        }
        let range = if !two {
            (
                2.,
                96.,
                seconds,
                if task.gpu {
                    "Intel Quick Sync"
                } else {
                    "Compressing video"
                },
            )
        } else if pass == 1 {
            (2., 43., seconds, "Analyzing · pass 1 of 2")
        } else {
            (45., 53., seconds, "Encoding · pass 2 of 2")
        };
        execute(c, work, None, stop, report, range)?;
    }
    Ok(file)
}
struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        if self
            .0
            .file_name()
            .is_some_and(|v| v.to_string_lossy().starts_with(".fileflux-"))
            && self
                .0
                .symlink_metadata()
                .is_ok_and(|m| m.is_dir() && !m.is_symlink())
        {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
}
// MoveFileW never replaces a destination, including one created by a concurrent job.
fn publish(src: &Path, dir: &Path, stem: &str) -> Result<PathBuf> {
    let ext = src
        .extension()
        .context("Missing file extension")?
        .to_str()
        .context("Invalid extension")?;
    ensure!(
        ext.len() <= 12 && ext.chars().all(|x| x.is_ascii_alphanumeric()),
        "Invalid result type"
    );
    for i in 1..10000 {
        let suffix = if i == 1 {
            String::new()
        } else {
            format!(" ({i})")
        };
        let dest = dir.join(format!("{stem}{suffix}.{ext}"));
        if unsafe { MoveFileW(wide(src).as_ptr(), wide(&dest).as_ptr()) } != 0 {
            return Ok(dest);
        }
        let err = std::io::Error::last_os_error();
        if err.kind() != std::io::ErrorKind::AlreadyExists {
            return Err(err.into());
        }
    }
    bail!("Choose another folder for your exports.")
}
pub fn run(t: &Task, stop: &Stop, report: &Report) -> Result<Record> {
    let start = Instant::now();
    let _lock = if t.extra.is_null() {
        Some(t.input.guard()?)
    } else {
        None
    };
    ensure!(t.dest.is_absolute(), "Choose an absolute output folder.");
    fs::create_dir_all(&t.dest)?;
    if t.plan["tool"] == "compress" && t.plan["preset"] == "target" {
        let space = free(&t.dest);
        ensure!(
            space == 0 || space > n(&t.plan["megabytes"]) as u64 * 1_000_000 + 16_000_000,
            "Insufficient free space in the output folder."
        );
    }
    let key = id();
    let wd = t.dest.join(format!(".fileflux-{key}"));
    fs::create_dir(&wd)?;
    let _scratch = Scratch(wd.clone());
    let tool = s(&t.plan["tool"]);
    let file = if tool == "compress" && t.extra.is_null() {
        compress(t, &wd, stop, report)?
    } else {
        let mut data = t.extra.clone();
        if data.is_null() {
            data = serde_json::to_value(&t.input)?;
            data["plan"] = t.plan.clone()
        }
        let mut c = python();
        c.env("FILEFLUX_DATA", &t.base);
        execute(
            c,
            &wd,
            Some(&data),
            stop,
            report,
            (0., 0., 0., "Converting"),
        )?
        .context("Missing worker result")?
    };
    ensure!(
        file.canonicalize()?.starts_with(wd.canonicalize()?) && file.is_file(),
        "Invalid worker result"
    );
    let bytes = file.metadata()?.len();
    ensure!(bytes > 0, "The result is empty.");
    ensure!(!stop.load(Ordering::Acquire), "Canceled");
    let mut stem = t
        .input
        .src
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .chars()
        .take(88)
        .collect::<String>();
    stem = stem.trim_end_matches([' ', '.']).into();
    if t.extra["zip"].is_array() {
        stem = "FileFlux batch".into()
    } else {
        stem += match tool {
            "compress" => "-compressed",
            "transcribe" => "-transcript",
            "extract" => "-audio",
            _ => "",
        }
    }
    if tool == "transcribe" {
        let review = t.base.join("Reviews").join(&key);
        fs::create_dir_all(&review)?;
        if t.extra["export"].is_object() {
            save(&review.join("speech.json"), &t.extra["export"])?;
        } else {
            for f in ["speech.json", "preview.mp3"] {
                fs::copy(wd.join(f), review.join(f))?;
            }
        }
    }
    let out = publish(&file, &t.dest, &stem)?;
    Ok(Record {
        input: t.input.clone(),
        plan: t.plan.clone(),
        gpu: t.gpu,
        out,
        bytes,
        seconds: start.elapsed().as_secs_f64(),
        date: chrono::Local::now().format("%b %d, %Y   %H:%M").to_string(),
        key,
    })
}

pub fn available_for_pair() -> bool {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    unsafe {
        let mut m: MEMORYSTATUSEX = std::mem::zeroed();
        m.dwLength = std::mem::size_of_val(&m) as u32;
        GlobalMemoryStatusEx(&mut m) != 0
            && m.ullAvailPhys > 4 * 1024u64 * 1024 * 1024
            && std::thread::available_parallelism().is_ok_and(|p| p.get() >= 12)
    }
}
pub fn instance(dir: &Path) -> std::io::Result<File> {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    fs::create_dir_all(dir)?;
    let guard = File::options()
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .open(dir.join("window.lock"));
    if let Err(e) = &guard {
        if e.raw_os_error() == Some(32) {
            let title: Vec<u16> = "FileFlux Native\0".encode_utf16().collect();
            unsafe {
                let h = FindWindowW(std::ptr::null(), title.as_ptr());
                if !h.is_null() {
                    if IsIconic(h) != 0 {
                        ShowWindow(h, SW_RESTORE);
                    }
                    SetForegroundWindow(h);
                }
            }
        }
    }
    guard
}
