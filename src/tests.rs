use super::engine::*;
use serde_json::{json, Value as V};
use std::{fs, path::PathBuf, sync::atomic::Ordering, time::Instant};
fn qa() -> PathBuf {
    root().join("qa")
}
fn fixture() -> PathBuf {
    qa().join("Motion test.mp4")
}
fn task(input: Input, plan: V) -> Task {
    Task {
        input,
        plan,
        gpu: false,
        dest: qa().join("exports").join(id()),
        base: qa().join("isolated"),
        extra: V::Null,
    }
}
#[test]
fn parity() {
    let original: V =
        serde_json::from_slice(&fs::read(qa().join("original.json")).unwrap()).unwrap();
    let mut rows = vec![];
    for row in original.as_array().unwrap() {
        let start = Instant::now();
        let f = read(fixture()).unwrap();
        let input = start.elapsed().as_secs_f64();
        let mut t = task(f, row["plan"].clone());
        t.dest = qa().join("compare").join(id());
        let r = run(&t, &Stop::default(), &|_, _| {}).unwrap();
        let total = start.elapsed().as_secs_f64();
        let hash=quiet(root().join(r".venv\Scripts\python.exe")).args(["-I","-B","-c","import hashlib,sys;print(hashlib.file_digest(open(sys.argv[1],'rb'),'sha256').hexdigest())"]).arg(&r.out).output().unwrap();
        let hash = String::from_utf8_lossy(&hash.stdout).trim().to_owned();
        println!(
            "{} {} {:.3}s {} bytes {}",
            t.plan["preset"],
            t.plan["codec"],
            total,
            r.bytes,
            &hash[..10]
        );
        rows.push(json!({"sha":hash,"seconds":total,"read":input,"bytes":r.bytes,"match":hash==row["sha"]}));
        assert_eq!(hash, row["sha"]);
    }
    save(&qa().join("native.json"), &rows).unwrap();
}
#[test]
fn gpu() {
    let f = read(fixture()).unwrap();
    let mut t = task(f, cfg()["default"].clone());
    t.gpu = true;
    let r = run(&t, &Stop::default(), &|_, _| {}).unwrap();
    let check = read(r.out).unwrap();
    assert_eq!(check.info["width"], 1280);
    assert_eq!(check.tracks(), 1);
    assert!(n(&check.info["duration"]) >= 18.);
    println!("GPU {:.3}s {} bytes", r.seconds, r.bytes);
}
#[test]
fn safe_queue() {
    let f = read(fixture()).unwrap();
    let mut t = task(f, cfg()["default"].clone());
    let stop = Stop::default();
    assert!(run(&t, &stop, &|_, _| stop.store(true, Ordering::Release)).is_err());
    assert_eq!(fs::read_dir(&t.dest).unwrap().count(), 0);
    t.input.size += 1;
    assert!(run(&t, &Stop::default(), &|_, _| {}).is_err());
    t.input.size -= 1;
    t.plan["preset"] = json!("target");
    t.plan["megabytes"] = json!(999);
    assert!(run(&t, &Stop::default(), &|_, _| {}).is_err());
    t.plan["megabytes"] = json!(0.01);
    assert!(run(&t, &Stop::default(), &|_, _| {}).is_err());
    assert_eq!(read(fixture()).unwrap().size, t.input.size);
}
#[test]
fn worker() {
    let f = read(fixture()).unwrap();
    let mut t = task(f, cfg()["default"].clone());
    t.plan["tool"] = json!("extract");
    t.plan["target"] = json!("mp3");
    t.plan["end"] = json!(1);
    let a = run(&t, &Stop::default(), &|_, _| {}).unwrap();
    let b = run(&t, &Stop::default(), &|_, _| {}).unwrap();
    assert_ne!(a.out, b.out);
    assert_eq!(a.bytes, b.bytes);
    assert_eq!(read(a.out.clone()).unwrap().tracks(), 1);
    t.extra = json!({"zip":[a.out,b.out]});
    assert!(run(&t, &Stop::default(), &|_, _| {}).unwrap().bytes >= a.bytes * 2);
}
#[test]
fn app_round_trip() {
    let ctx = egui::Context::default();
    let base = qa().join("ui").join(id());
    let mut a = super::App::new(&ctx, base.clone(), false);
    a.add(&ctx, 2, vec![fixture(), fixture()], None);
    let until = Instant::now() + std::time::Duration::from_secs(20);
    while a.reading > 0 {
        a.process(&ctx);
        assert!(Instant::now() < until);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(a.jobs.len(), 2);
    for j in &mut a.jobs {
        j.plan["end"] = json!(1);
    }
    a.enqueue();
    a.process(&ctx);
    assert!(a.jobs.iter().all(|j| j.status == super::Status::Running));
    while a.jobs.iter().any(super::Job::busy) {
        std::thread::sleep(std::time::Duration::from_millis(50));
        a.process(&ctx);
        assert!(Instant::now() < until);
    }
    assert_eq!(a.history.len(), 2);
    assert_ne!(a.history[0].out, a.history[1].out);
    a.prefs["dark"] = json!(true);
    a.save_settings();
    drop(a);
    let b = super::App::new(&ctx, base, false);
    assert_eq!(b.history.len(), 2);
    assert!(b.history.iter().all(|r| r.out.is_file()));
    assert_eq!(b.prefs["dark"], true);
    assert!(b.jobs.is_empty());
}
#[test]
fn click_flow() {
    use egui::*;
    let ctx = Context::default();
    let base = qa().join("ui").join(id());
    let mut app = super::App::new(&ctx, base, false);
    let mut elapsed = 0.;
    let mut click = |app: &mut super::App, x: f32, y: f32| {
        for state in [None, None, Some(true), Some(false), None, None] {
            elapsed += 0.04;
            let mut raw = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1240., 780.))),
                time: Some(elapsed),
                ..Default::default()
            };
            let pos = pos2(x, y);
            raw.events.push(Event::PointerMoved(pos));
            if let Some(pressed) = state {
                raw.events.push(Event::PointerButton {
                    pos,
                    pressed,
                    button: PointerButton::Primary,
                    modifiers: Modifiers::NONE,
                });
            }
            let _ = ctx.run(raw, |ctx| app.paint(ctx));
        }
    };
    click(&mut app, 1100., 235.);
    assert_eq!(app.draft["preset"], "high");
    click(&mut app, 1100., 170.);
    assert_eq!(app.draft["target"], "mkv");
    app.insert(0, read(fixture()).unwrap(), None);
    app.insert(0, read(fixture()).unwrap(), None);
    assert_eq!(app.jobs[0].plan["preset"], "high");
    click(&mut app, 942., 251.);
    assert_eq!(app.jobs[0].plan["preset"], "balanced");
    click(&mut app, 1150., 124.);
    assert_eq!(app.jobs[1].plan["preset"], "balanced");
    click(&mut app, 470., 305.);
    assert_eq!(app.selected[0], app.jobs[1].key);
    click(&mut app, 1060., 703.);
    assert!(app.jobs.iter().all(|j| j.busy()));
    click(&mut app, 799., 122.);
    assert!(!app.jobs.iter().any(|j| j.busy()));
    for (i, y) in [150., 197., 246., 294., 399., 447., 729.]
        .into_iter()
        .enumerate()
    {
        click(&mut app, 85., y);
        assert_eq!(app.page, i)
    }
    click(&mut app, 80., 197.);
    click(&mut app, 940., 202.);
    assert_eq!(app.page, 5);
}
#[test]
fn mkv_no_audio_and_uppercase() {
    let mut t = task(read(fixture()).unwrap(), cfg()["default"].clone());
    t.plan["target"] = json!("mkv");
    t.plan["mute"] = json!(true);
    t.plan["resolution"] = json!(360);
    t.plan["fps"] = json!(15);
    let r = run(&t, &Stop::default(), &|_, _| {}).unwrap();
    let f = read(r.out).unwrap();
    assert_eq!(f.tracks(), 0);
    assert_eq!(f.info["height"], 360);
    assert_eq!(n(&f.info["fps"]), 15.);
    let p = f.plan("extract", &super::defaults());
    assert!(p.is_err());
    assert!(!f.options("convert").contains(&"mp3"));
}
#[test]
#[ignore]
fn pairs() {
    let mut t = task(read(fixture()).unwrap(), cfg()["default"].clone());
    let mut rows = vec![];
    for i in 0..6 {
        let start = Instant::now();
        let job = || run(&t, &Stop::default(), &|_, _| {}).unwrap().out;
        let pair = i % 2 == 1;
        let (a, b) = if pair {
            std::thread::scope(|s| {
                let f = s.spawn(job);
                let b = job();
                (f.join().unwrap(), b)
            })
        } else {
            (job(), job())
        };
        let secs = start.elapsed().as_secs_f64();
        assert_eq!(fs::read(&a).unwrap(), fs::read(&b).unwrap());
        assert_eq!(fs::metadata(&a).unwrap().len(), 4300012);
        println!("pair={pair} {secs:.3}");
        rows.push(json!({"pair":pair,"seconds":secs}));
    }
    save(&qa().join("pairs.json"), &rows).unwrap();
    t.input = read(qa().join("Long test.mp4")).unwrap();
    t.gpu = true;
    let r = run(&t, &Stop::default(), &|_, _| {}).unwrap();
    println!("QSV 1080p {:.3} {} bytes", r.seconds, r.bytes);
}
#[test]
#[ignore]
fn minute() {
    let raw: V =
        serde_json::from_slice(&fs::read(qa().join("long-reference.json")).unwrap()).unwrap();
    let start = Instant::now();
    let f = read(qa().join("Long test.mp4")).unwrap();
    let input = start.elapsed().as_secs_f64();
    let t = task(f, raw[0]["plan"].clone());
    let r = run(&t, &Stop::default(), &|_, _| {}).unwrap();
    let total = start.elapsed().as_secs_f64();
    let hash=quiet(root().join(r".venv\Scripts\python.exe")).args(["-I","-B","-c","import hashlib,sys;print(hashlib.file_digest(open(sys.argv[1],'rb'),'sha256').hexdigest())"]).arg(&r.out).output().unwrap();
    let hash = String::from_utf8_lossy(&hash.stdout).trim().to_owned();
    println!("1080p {:.3}s {} bytes {}", total, r.bytes, &hash[..10]);
    save(&qa().join("long-native.json"),&json!({"sha":hash,"seconds":total,"read":input,"bytes":r.bytes,"match":hash==raw[0]["sha"]})).unwrap();
    assert_eq!(hash, raw[0]["sha"]);
}
