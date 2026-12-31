"""Offline transcription. Timings are relative to the source file."""

import json

from .catalog import EXPORTS, whisper_models
from .media import audio_input, ff, interval


def stamp(t, separator=","):
    total = round(t * 1000)
    h, rem = divmod(total, 3600000)
    m, rem = divmod(rem, 60000)
    s, ms = divmod(rem, 1000)
    return f"{h:02d}:{m:02d}:{s:02d}{separator}{ms:03d}"


def export(data, kind, out):
    if kind not in EXPORTS:
        raise ValueError("Invalid transcript format")
    path = out / ("transcript." + kind)
    lines = data["segments"]
    if kind == "json":
        value = json.dumps(data, indent=2, ensure_ascii=False)
    elif kind in ("txt", "docx", "pdf"):
        value = "\n".join(l["text"].strip() for l in lines if l["text"].strip())
        if kind != "txt":
            from .documents import office, to_docx

            if kind == "docx":
                return to_docx([value], path)
            return office(to_docx([value], out / "transcript.docx"), "pdf", out)
    else:
        value = "WEBVTT\n\n" if kind == "vtt" else ""
        sep = "." if kind == "vtt" else ","
        for i, line in enumerate(lines):
            if not line["text"].strip():
                continue
            text = line["text"].strip().replace("\r", "").replace("\n\n", "\n")
            if kind == "vtt":
                text = (
                    text.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")
                )
            value += f"{i + 1}\n{stamp(line['start'], sep)} --> {stamp(line['end'], sep)}\n{text}\n\n"
    path.write_text(value, encoding="utf8")
    return path


def transcribe(src, out, info, p, report):
    import numpy as np

    duration = interval(info, p)
    audio = out / "voice.pcm"
    ff(
        [*audio_input(src, info, p), "-ac", "1", "-ar", "16000", "-f", "f32le", audio],
        duration,
        report,
        "Preparing audio",
        2,
        7,
    )
    report(10, "Loading local Whisper model")
    from faster_whisper import WhisperModel

    samples = np.memmap(audio, dtype="<f4", mode="r")
    model = WhisperModel(
        str(whisper_models()[p.model]),
        device="cpu",
        compute_type="int8",
        cpu_threads=6,
        local_files_only=True,
    )
    report(15, "Detecting speech")
    segments, meta = model.transcribe(
        samples,
        language=None if p.lang == "auto" else p.lang,
        task="translate" if p.translate else "transcribe",
        beam_size=3,
        word_timestamps=True,
        condition_on_previous_text=False,
        vad_filter=True,
        vad_parameters={"min_silence_duration_ms": 550},
    )
    rows = []

    def add(a, b, text):
        if text.strip():
            rows.append(
                dict(
                    start=round(float(a) + p.start, 3),
                    end=round(float(b) + p.start, 3),
                    text=text.strip(),
                )
            )

    for segment in segments:
        report(
            16 + 78 * min(1, float(segment.end) / max(len(samples) / 16000, 0.1)),
            "Transcribing speech",
        )
        words = segment.words or []
        if not words:
            add(segment.start, segment.end, segment.text)
        line = []
        for j, word in enumerate(words):
            line.append(word)
            text = "".join(w.word for w in line)
            if (
                len(text) > 66
                or word.end - line[0].start >= 5
                or j == len(words) - 1
                or (len(text) >= 24 and text.endswith((".", "?", "!", "。")))
            ):
                add(line[0].start, word.end, text)
                line = []
    if not rows:
        raise ValueError(
            "No speech detected. Check the selected track or try another language."
        )
    data = {
        "language": meta.language,
        "translated": p.translate,
        "model": p.model,
        "segments": rows,
    }
    (out / "speech.json").write_text(
        json.dumps(data, ensure_ascii=False), encoding="utf8"
    )
    ff(
        [
            "-f",
            "f32le",
            "-ar",
            "16000",
            "-ac",
            "1",
            "-i",
            audio,
            "-b:a",
            "48k",
            out / "preview.mp3",
        ],
        duration,
        report,
        "Preparing playback",
        94,
        2,
    )
    report(96, "Preparing transcript")
    return export(data, p.target, out)
