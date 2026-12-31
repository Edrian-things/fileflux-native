import json
import math
import os
import subprocess
from fractions import Fraction
from pathlib import Path

from .catalog import AUDIO_CODEC, LOSSLESS

HIDDEN = {"creationflags": getattr(subprocess, "CREATE_NO_WINDOW", 0)}
INPUT = [
    "-protocol_whitelist",
    "file,pipe",
    "-format_whitelist",
    "mov,matroska,webm,avi,mpegts,mpeg,mpegvideo,flv,asf,mxf,wtv,ogg,wav,mp3,aac,flac,alac,aiff,ac3,eac3,amr,caf,au,wv,tta,ape,dts,rm,tak,w64,voc,gif,webp_pipe,apng",
]
FF = [
    "ffmpeg",
    "-nostdin",
    "-loglevel",
    "error",
    "-hide_banner",
    "-y",
    "-progress",
    "pipe:1",
    "-nostats",
]


def probe(path):
    run = subprocess.run(
        [
            "ffprobe",
            "-v",
            "error",
            *INPUT,
            "-show_streams",
            "-show_format",
            "-of",
            "json",
            path,
        ],
        timeout=60,
        capture_output=True,
        **HIDDEN,
    )
    if run.returncode:
        raise ValueError(
            "No readable audio or video stream. Check that this is a playable file."
        )
    raw = json.loads(run.stdout)
    streams = raw["streams"]
    audio = [
        dict(
            codec=s["codec_name"],
            channels=s.get("channels", 1),
            rate=s.get("sample_rate", ""),
            title=s.get("tags", {}).get("title", ""),
        )
        for s in streams
        if s["codec_type"] == "audio"
    ]
    v = next(
        (
            s
            for s in streams
            if s["codec_type"] == "video"
            and not s.get("disposition", {}).get("attached_pic")
        ),
        {},
    )
    if not audio and not v:
        raise ValueError("The file has no playable tracks.")
    duration = float(raw["format"].get("duration") or v.get("duration") or 0)
    width, height = v.get("width", 0), v.get("height", 0)
    if any(s.get("rotation", 0) % 180 for s in v.get("side_data_list", [])):
        width, height = height, width
    try:
        fps = float(Fraction(v.get("avg_frame_rate", "0/1")))
    except (ValueError, ZeroDivisionError):
        fps = 0
    return {
        "video": v.get("codec_name", ""),
        "tracks": audio,
        "duration": duration if math.isfinite(duration) else 0,
        "width": width,
        "height": height,
        "fps": round(fps, 2),
    }


def ff(args, seconds, report, label, begin=2, span=96):
    error = Path("ffmpeg.log")
    with (
        error.open("wb") as log,
        subprocess.Popen(
            [*FF, *args], stdout=subprocess.PIPE, stderr=log, **HIDDEN
        ) as proc,
    ):
        report(begin, label)
        for line in proc.stdout:
            if line.startswith(b"out_time_us=") and seconds:
                try:
                    t = int(line.split(b"=")[1]) / 1e6
                except ValueError:
                    continue
                report(begin + span * max(0, min(1, t / seconds)), label)
        code = proc.wait()
    if code:
        detail = error.read_text(errors="replace").strip().splitlines()
        raise ValueError(
            "Encoding failed. Try another format or sample rate. "
            + (" ".join(detail[:2]))[:240]
        )


def interval(info, p):
    end = (
        min(info["duration"], p.end)
        if p.end and info["duration"]
        else p.end or info["duration"]
    )
    return max(0, end - p.start)


def audio_input(path, info, p):
    length = interval(info, p)
    return [
        "-ss",
        str(p.start),
        *INPUT,
        "-i",
        path,
        *(["-t", str(length)] if length else []),
        "-map",
        f"0:a:{p.track - 1}",
        "-vn",
        "-map_metadata",
        "-1",
    ]


def extract(path, folder, info, p, report):
    t = p.target
    ext = {"alac": "m4a", "aif": "aiff", "m4r": "m4r"}.get(t, t)
    dest = folder / ("result." + ext)
    args = audio_input(path, info, p) + ["-c:a", AUDIO_CODEC[t]]
    rate = p.rate
    channels = p.channels
    br = p.bitrate
    if t in ("amr", "spx"):
        rate = 8000 if t == "amr" else 16000
        channels = 1
        br = 12.2 if t == "amr" else 32
    elif t in ("opus", "mka"):
        rate = 48000
    elif t in ("wma", "mp2", "ac3", "eac3"):
        rate = rate if rate in [32000, 44100, 48000] else 48000
        if t == "wma":
            br = min(br, 192)
    elif t == "mp3" and rate > 48000:
        rate = 48000
    if not channels:
        channels = (
            min(2, info["tracks"][p.track - 1]["channels"]) if t not in LOSSLESS else 0
        )
    if channels:
        args += ["-ac", str(channels)]
    if rate:
        args += ["-ar", str(rate)]
    if p.normalize:
        args += ["-af", "loudnorm=I=-16:TP=-1.5:LRA=11"]
    if t in ("ogg", "oga"):
        args += ["-q:a", str(max(0, min(10, round(br / 32) - 1)))]
    elif t not in LOSSLESS:
        args += ["-b:a", str(br) + "k"]
    if t in ("m4r", "alac"):
        args += ["-f", "ipod"]
    if t == "spx":
        args += ["-f", "ogg"]
    ff([*args, dest], interval(info, p), report, "Encoding audio")
    return dest


def video(path, folder, info, p, report):
    t = p.target
    dest = folder / ("result." + t)
    comp = p.tool == "compress"
    length = info["duration"]
    args = [*INPUT, "-i", path, "-map", "0:V:0", "-map_metadata", "-1"]
    audio = not p.mute and bool(info.get("tracks")) and t not in ("png", "jpg", "gif")
    scale = "scale=trunc(iw/2)*2:trunc(ih/2)*2"
    if p.resolution:
        short = p.resolution
        scale = f"scale='if(gte(iw,ih),-2,trunc(min(iw,{short})/2)*2)':'if(gte(iw,ih),trunc(min(ih,{short})/2)*2,-2)'"
    filters = [scale, "setsar=1"]
    if p.fps:
        filters.insert(0, "fps=" + str(p.fps))
    if t in ("jpg", "png"):
        ff(
            [*args, "-frames:v", "1", "-q:v", "2", dest],
            0,
            report,
            "Saving first frame",
        )
        return dest
    if t == "gif":
        vf = "fps=12,scale='min(800,iw)':-2:flags=lanczos,split[a][b];[a]palettegen=stats_mode=diff[pal];[b][pal]paletteuse=dither=bayer"
        ff(
            [*args, "-vf", vf, "-loop", "0", dest],
            length,
            report,
            "Generating animation",
        )
        return dest
    v, a = {
        "webm": ("libvpx-vp9", "libopus"),
        "avi": ("mpeg4", "libmp3lame"),
        "wmv": ("wmv2", "wmav2"),
        "mpg": ("mpeg2video", "mp2"),
        "mpeg": ("mpeg2video", "mp2"),
        "ogv": ("libtheora", "libvorbis"),
        "flv": ("libx264", "aac"),
    }.get(
        t,
        (
            "libx265"
            if comp and p.codec == "hevc" and p.preset != "target"
            else "libx264",
            "aac",
        ),
    )
    args += [
        "-vf",
        ",".join(filters),
        "-pix_fmt",
        "yuv420p",
        "-c:v",
        v,
        "-threads",
        "6",
    ]
    if t in ("mpg", "mpeg", "avi"):
        args += ["-r", "30"]
    if v in ("libx264", "libx265"):
        args += ["-preset", "veryfast"]
    if v == "libx265":
        args += ["-x265-params", "pools=4:log-level=error", "-tag:v", "hvc1"]
    if v == "libvpx-vp9":
        args += ["-row-mt", "1", "-cpu-used", "4", "-b:v", "0", "-crf", "30"]
    if v in ("mpeg2video", "mpeg4", "wmv2", "libtheora"):
        args += ["-q:v", "4"]
    audio_rate = 96 if comp and p.preset == "small" else 128
    soundtrack = (
        [
            "-map",
            "0:a:0",
            "-c:a",
            a,
            "-ac",
            "2",
            "-ar",
            "48000",
            "-b:a",
            f"{audio_rate}k",
        ]
        if audio
        else ["-an"]
    )
    finish = ["-movflags", "+faststart"] if t in ("mp4", "mov", "m4v") else []
    if t == "m4v":
        finish += ["-f", "mp4"]
    if comp and p.preset == "target":
        if not length:
            raise ValueError("Duration is required for target size compression.")
        rate = int(p.megabytes * 8000 * 0.963 / length) - (audio_rate if audio else 0)
        if rate < 50:
            raise ValueError(
                "That target is too small. Increase the size or mute audio."
            )
        args += ["-b:v", str(rate) + "k", "-passlogfile", "pass"]
        ff(
            [*args, "-pass", "1", "-an", "-f", "null", os.devnull],
            length,
            report,
            "Measuring complexity · pass 1 of 2",
            2,
            43,
        )
        ff(
            [*args, "-pass", "2", *soundtrack, *finish, dest],
            length,
            report,
            "Encoding · pass 2 of 2",
            45,
            53,
        )
    else:
        if v in ("libx264", "libx265"):
            crf = {"high": 21, "balanced": 26, "small": 32}[p.preset] if comp else 19
            args += ["-crf", str(crf)]
        ff(
            [*args, *soundtrack, *finish, dest],
            length,
            report,
            "Compressing video" if comp else "Encoding video",
        )
    return dest
