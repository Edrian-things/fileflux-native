use super::*;
use egui::*;
use look::*;
fn field(ui: &mut Ui, title: &str) {
    let c = colors(ui);
    txt(ui, title, 12.5, c.sub, true);
    ui.add_space(-3.);
}
fn pick(ui: &mut Ui, p: &mut V, key: &str, title: &str, opts: Vec<(V, String)>) {
    field(ui, title);
    let current = opts
        .iter()
        .find(|(k, _)| k == &p[key])
        .map(|(_, v)| v.as_str())
        .unwrap_or("Choose");
    let w = ui.available_width();
    let text = fit(ui.painter(), current, w - 44., 13.5, true);
    ComboBox::from_id_salt(key)
        .width(w)
        .selected_text(text)
        .show_ui(ui, |ui| {
            for (k, v) in opts {
                ui.selectable_value(&mut p[key], k, v);
            }
        });
}
fn pairs(ui: &mut Ui, p: &mut V, k: &str, label: &str, vals: &[(&str, &str)]) {
    pick(
        ui,
        p,
        k,
        label,
        vals.iter()
            .map(|&(a, b)| (json!(a), b.to_string()))
            .collect(),
    )
}
fn names(ui: &mut Ui, p: &mut V, k: &str, title: &str, vals: Vec<&str>) {
    pick(
        ui,
        p,
        k,
        title,
        vals.iter().map(|&s| (json!(s), s.to_uppercase())).collect(),
    )
}
fn nums(ui: &mut Ui, p: &mut V, k: &str, title: &str, vals: &[u64], suffix: &str) {
    pick(
        ui,
        p,
        k,
        title,
        vals.iter()
            .map(|&x| {
                (
                    json!(x),
                    if x == 0 {
                        "Original".to_string()
                    } else {
                        format!("{x}{suffix}")
                    },
                )
            })
            .collect(),
    )
}
fn number(ui: &mut Ui, p: &mut V, k: &str, title: &str, lo: f64, hi: f64, decimals: usize) {
    field(ui, title);
    let mut v = n(&p[k]);
    if ui
        .add_sized(
            [ui.available_width(), 32.],
            DragValue::new(&mut v)
                .range(lo..=hi)
                .speed(if decimals > 0 { 0.1 } else { 1. })
                .max_decimals(decimals),
        )
        .on_hover_text("Click to type, or drag to adjust")
        .changed()
    {
        p[k] = if decimals == 0 {
            json!(v.round() as u64)
        } else {
            json!(v)
        }
    }
}
pub fn check(ui: &mut Ui, p: &mut V, k: &str, title: &str) {
    let mut v = yes(&p[k]);
    if ui.checkbox(&mut v, title).changed() {
        p[k] = json!(v)
    }
}
const PRESETS: [(&str, &str); 4] = [
    ("balanced", "Balanced"),
    ("high", "Higher quality"),
    ("small", "Smaller file"),
    ("target", "Target size"),
];
fn presets(ui: &mut Ui, p: &mut V) {
    let c = colors(ui);
    field(ui, "Compression");
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 81.), Sense::hover());
    let w = (r.width() - 8.) / 2.;
    for (i, (k, title)) in PRESETS.into_iter().enumerate() {
        let a = at(
            r.left() + (i % 2) as f32 * (w + 8.),
            r.top() + (i / 2) as f32 * 44.,
            w,
            37.,
        );
        let resp = hit(ui, a, k);
        if resp.clicked() {
            p["preset"] = json!(k)
        }
        let on = p["preset"] == k;
        let ac = if on { c.accent } else { c.dim };
        let ptr = ui.painter();
        ptr.rect(
            a,
            7.,
            if on || resp.hovered() {
                c.tint
            } else {
                c.paper
            },
            Stroke::new(
                if on { 1.4f32 } else { 1.0f32 },
                if on { ac } else { c.line },
            ),
            StrokeKind::Inside,
        );
        let pt = a.left_center() + vec2(16., 0.);
        ptr.circle_stroke(pt, 6., Stroke::new(1.3f32, if on { ac } else { c.dim }));
        if on {
            ptr.circle_filled(pt, 3.3, ac);
        }
        left(
            ptr,
            pt + vec2(13., -0.5),
            title,
            13.,
            if on { ac } else { c.fg },
            true,
        );
        resp.on_hover_text(
            [
                "H.264 or HEVC · CRF 26",
                "H.264 or HEVC · CRF 21",
                "CRF 32 · 96 kbps audio",
                "Two-pass H.264 · approximate MB",
            ][i],
        );
    }
}
const LANG: &[(&str, &str)] = &[
    ("auto", "Detect automatically"),
    ("tl", "Filipino / Tagalog"),
    ("en", "English"),
    ("ja", "Japanese"),
    ("ko", "Korean"),
    ("zh", "Chinese"),
    ("es", "Spanish"),
    ("id", "Indonesian"),
    ("ms", "Malay"),
    ("vi", "Vietnamese"),
    ("th", "Thai"),
    ("hi", "Hindi"),
    ("de", "German"),
    ("fr", "French"),
    ("it", "Italian"),
    ("pt", "Portuguese"),
    ("ru", "Russian"),
    ("ar", "Arabic"),
    ("nl", "Dutch"),
    ("tr", "Turkish"),
    ("pl", "Polish"),
    ("uk", "Ukrainian"),
    ("sv", "Swedish"),
    ("ta", "Tamil"),
    ("bn", "Bengali"),
    ("ur", "Urdu"),
    ("yue", "Cantonese"),
];
fn speech(ui: &mut Ui, p: &mut V) {
    pairs(ui, p, "lang", "Spoken language", LANG);
    names(
        ui,
        p,
        "model",
        "Local Whisper model",
        list(&cfg()["models"]),
    );
}
fn rate(ui: &mut Ui, p: &mut V) {
    let vals = &[48, 64, 96, 128, 160, 192, 224, 256, 320];
    nums(
        ui,
        p,
        "bitrate",
        "Bitrate",
        if p["target"] == "wma" {
            &vals[..6]
        } else {
            vals
        },
        " kbps",
    )
}
pub fn audio_defaults(ui: &mut Ui, p: &mut V) {
    names(ui, p, "audio", "Audio format", list(&cfg()["audio"]));
    rate(ui, p)
}
pub fn speech_defaults(ui: &mut Ui, p: &mut V) {
    names(
        ui,
        p,
        "export",
        "Transcript format",
        list(&cfg()["exports"]),
    );
    speech(ui, p)
}
pub fn settings(ui: &mut Ui, p: &mut V) {
    pairs(ui, p, "preset", "Default compression", &PRESETS);
    names(ui, p, "audio", "Audio format", list(&cfg()["audio"]));
    rate(ui, p);
    names(
        ui,
        p,
        "export",
        "Transcript format",
        list(&cfg()["exports"]),
    );
    speech(ui, p);
}
pub fn form(ui: &mut Ui, p: &mut V, gpu: &mut bool, src: Option<&Input>) {
    let c = colors(ui);
    let comp = p["tool"] == "compress";
    let trans = p["tool"] == "transcribe";
    let opts = src
        .map(|f| f.options(s(&p["tool"])))
        .unwrap_or_else(|| vec!["mp4", "mkv"]);
    if comp {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.;
            let w = (ui.available_width() - 6.) / 2.;
            for fmt in ["mp4", "mkv"] {
                let on = p["target"] == fmt;
                if ui
                    .add_sized(
                        [w, 34.],
                        Button::new(rt(
                            fmt.to_uppercase(),
                            13.5,
                            if on { c.accent } else { c.sub },
                            true,
                        ))
                        .fill(if on { c.tint } else { c.paper })
                        .stroke(Stroke::new(1.0f32, if on { c.edge } else { c.line })),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .clicked()
                {
                    p["target"] = json!(fmt)
                }
            }
        });
        ui.add_space(3.);
        presets(ui, p);
        if p["preset"] == "target" {
            *gpu = false;
            p["codec"] = json!("h264");
            number(ui, p, "megabytes", "Target size in MB", 0.01, 500000., 2);
            label(ui, "Two-pass H.264 · size is approximate");
            if let Some(input) = src {
                if n(&p["megabytes"]) * 1e6 >= input.size as f64 {
                    txt(ui, "Choose a size below the original.", 12.5, c.red, false)
                }
            }
        } else {
            let mut codec = json!({"encoder":if *gpu{"qsv"}else{s(&p["codec"])}});
            pairs(
                ui,
                &mut codec,
                "encoder",
                "Encoder",
                &[
                    ("h264", "H.264  ·  Original CPU profile"),
                    ("hevc", "H.265  ·  HEVC on CPU"),
                    ("qsv", "H.264  ·  Intel Quick Sync"),
                ],
            );
            *gpu = codec["encoder"] == "qsv";
            p["codec"] = if *gpu {
                json!("h264")
            } else {
                codec["encoder"].clone()
            };
            if *gpu {
                txt(
                    ui,
                    "GPU encoding changes file size and quality.",
                    12.5,
                    c.red,
                    false,
                )
            }
        }
    } else {
        names(ui, p, "target", "Output format", opts)
    }
    let t = s(&p["target"]).to_string();
    let t = t.as_str();
    let audio = has("audio", t);
    let video = has("video", t);
    let group = src.map_or("", |f| f.group());
    let pdf = src.is_some_and(|f| f.ext == "pdf")
        || (group == "Presentations" && matches!(t, "txt" | "png" | "jpg"));
    let img = group == "Images" && (has("images", t) || t == "pdf");
    if video {
        ui.columns(2, |u| {
            nums(
                &mut u[0],
                p,
                "resolution",
                "Resolution limit",
                &[0, 360, 480, 720, 1080, 1440, 2160],
                "p",
            );
            if !matches!(t, "mpg" | "mpeg" | "avi") {
                nums(
                    &mut u[1],
                    p,
                    "fps",
                    "Frame rate",
                    &[0, 15, 24, 25, 30, 60],
                    " fps",
                )
            }
        });
        if src.is_none_or(|f| f.tracks() > 0) {
            check(ui, p, "mute", "Remove audio")
        }
    }
    if trans {
        speech(ui, p)
    }
    if audio || trans {
        if audio && !matches!(t, "spx" | "amr") {
            if !has("lossless", t) {
                rate(ui, p)
            }
            if !matches!(t, "opus" | "mka") {
                nums(
                    ui,
                    p,
                    "rate",
                    "Sample rate",
                    match t {
                        "wma" | "mp2" | "ac3" | "eac3" => &[0, 32000, 44100, 48000],
                        "mp3" => &[0, 8000, 16000, 22050, 24000, 32000, 44100, 48000],
                        _ => &[0, 8000, 16000, 22050, 24000, 32000, 44100, 48000, 96000],
                    },
                    " Hz",
                )
            }
            pick(
                ui,
                p,
                "channels",
                "Channels",
                vec![
                    (json!(0), "Automatic".into()),
                    (json!(1), "Mono".into()),
                    (json!(2), "Stereo".into()),
                ],
            )
        }
        if let Some(arr) = src.and_then(|f| f.info["tracks"].as_array()) {
            pick(
                ui,
                p,
                "track",
                "Audio track",
                arr.iter()
                    .enumerate()
                    .map(|(i, x)| {
                        (
                            json!(i + 1),
                            format!(
                                "{}  ·  {}  ·  {} ch  {}",
                                i + 1,
                                s(&x["codec"]).to_uppercase(),
                                x["channels"],
                                s(&x["title"])
                            ),
                        )
                    })
                    .collect(),
            )
        }
        if trans {
            check(ui, p, "translate", "Translate to English")
        } else {
            check(ui, p, "normalize", "Normalize loudness")
        }
        ui.columns(2, |u| {
            number(&mut u[0], p, "start", "Start (sec)", 0., 9999999., 2);
            number(&mut u[1], p, "end", "End (sec)", 0., 9999999., 2)
        });
        label(ui, "Set end to 0 to use the full recording.");
    }
    if img {
        number(
            ui,
            p,
            "width",
            "Width in px (0 keeps original)",
            0.,
            16384.,
            0,
        )
    }
    if (img || pdf)
        && matches!(
            t,
            "jpg" | "jpeg" | "avif" | "webp" | "heic" | "heif" | "pdf"
        )
    {
        number(ui, p, "quality", "Quality (%)", 10., 100., 0)
    }
    if pdf {
        field(ui, "Pages");
        let mut pages = s(&p["pages"]).to_owned();
        if ui
            .add(
                TextEdit::singleline(&mut pages)
                    .hint_text("All pages or 1, 3-6")
                    .desired_width(f32::INFINITY),
            )
            .changed()
        {
            p["pages"] = json!(pages)
        }
        if !has("images", t) && t != "pptx" {
            pairs(
                ui,
                p,
                "ocr",
                "Text recognition",
                &[
                    ("auto", "Auto for scans"),
                    ("always", "Always use OCR"),
                    ("never", "Never use OCR"),
                ],
            )
        }
    }
    if (pdf && (has("images", t) || t == "pptx")) || (img && t == "pdf") {
        nums(ui, p, "dpi", "Resolution", &[96, 150, 200, 300], " DPI")
    }
    if !(img || pdf || audio || video || trans) {
        label(ui, "This format uses the original FileFlux settings.")
    }
}
