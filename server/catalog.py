"""Conversion routes shared by the validation layer and the format chooser."""

import os
from pathlib import Path
from typing import Literal

from pydantic import BaseModel, ConfigDict, Field

ROOT = Path(__file__).resolve().parents[1]
LOCAL = Path(os.environ.get("LOCALAPPDATA", Path.home())) / "FileFluxNative"
DATA = Path(os.environ.get("FILEFLUX_DATA", LOCAL)).resolve()
JOBS = DATA / "jobs"
JOBS.mkdir(exist_ok=True, parents=True)
OFFICE = Path(
    os.environ.get("FILEFLUX_OFFICE", LOCAL / "tools/office/program/soffice.com")
)
PANDOC = ROOT / ".venv/Lib/site-packages/pypandoc/files/pandoc.exe"


def whisper_models():
    base = Path.home() / ".cache/huggingface/hub"
    models = {}
    for size in ("medium", "large-v3", "small", "base", "tiny"):
        for path in base.glob(f"models--Systran--faster-whisper-{size}/snapshots/*"):
            if (path / "model.bin").is_file() and (path / "tokenizer.json").is_file():
                models[size] = path
                break
    return models


# Input suffixes and output suffixes are deliberately separate.
AUDIO = "mp3 aac m4a wav flac ogg opus aiff alac wma ac3 eac3 mp2 amr caf au mka wv tta spx oga m4r aif".split()
VIDEO = "mp4 mov mkv webm avi m4v mpg mpeg ts flv ogv wmv 3gp".split()
IMAGES = "png jpg jpeg webp avif heic heif bmp tiff tif gif ico".split()
FILES = {
    "Video": VIDEO + "mts m2ts 3g2 vob f4v mxf asf divx 3gpp wtv".split(),
    "Audio": AUDIO + "ape aifc m4b ac4 mpga dts ra tak weba aifc w64 voc mid".split(),
    "Images": IMAGES + "jfif jpe dib pcx tga ppm pgm pbm psd dds icns jxl apng".split(),
    "Documents": "pdf doc docx docm odt rtf txt md markdown html htm epub tex rst fb2 org ott dot dotx wps sxw".split(),
    "Spreadsheets": "xlsx xls xlsm xlsb ods csv tsv xlt xltx dif dbf".split(),
    "Presentations": "pptx ppt pptm odp pps ppsx pot potx".split(),
    "Data": "json yaml yml xml jsonl ndjson".split(),
    "Subtitles": "srt vtt ass ssa sub".split(),
    "Fonts": "ttf otf woff woff2".split(),
    "Archives": "zip 7z tar tgz tbz2 txz".split(),
}
# Advertise only installed decoders.
FILES["Audio"] = list(
    dict.fromkeys(x for x in FILES["Audio"] if x not in ("mid", "ac4"))
)
FILES["Images"].remove("jxl")
GROUP = {s: g for g, exts in FILES.items() for s in exts}
ARCHIVE = FILES["Archives"]
SHEETS = "xlsx csv tsv ods xls json jsonl yaml".split()
OFFICE_DOC = "docx pdf odt doc rtf txt".split()
DOC = OFFICE_DOC + "html md epub rst tex fb2 org".split()
PDF = "docx txt png jpg webp tiff pptx xlsx csv md html odt rtf doc".split()
SUBS = "srt vtt ass ssa txt json".split()
EXPORTS = "txt srt vtt docx pdf json".split()
LOSSLESS = "wav flac aiff alac caf au wv tta aif".split()
AUDIO_CODEC = {
    "mp3": "libmp3lame",
    "aac": "aac",
    "m4a": "aac",
    "wav": "pcm_s16le",
    "flac": "flac",
    "ogg": "libvorbis",
    "opus": "libopus",
    "aiff": "pcm_s16be",
    "alac": "alac",
    "wma": "wmav2",
    "ac3": "ac3",
    "eac3": "eac3",
    "mp2": "mp2",
    "amr": "libopencore_amrnb",
    "caf": "pcm_s16be",
    "au": "pcm_s16be",
    "mka": "libopus",
    "wv": "wavpack",
    "tta": "tta",
    "spx": "libspeex",
    "oga": "libvorbis",
    "m4r": "aac",
    "aif": "pcm_s16be",
}


def options(src):
    group = GROUP.get(src)
    if group == "Video":
        values = VIDEO + AUDIO + ["gif", "png", "jpg"]
    elif group == "Audio":
        values = AUDIO
    elif group == "Images":
        values = (
            IMAGES
            + ["pdf", "docx", "txt"]
            + (["mp4", "webm"] if src in ("gif", "webp", "apng") else [])
        )
    elif src == "pdf":
        values = PDF
    elif group == "Documents":
        values = DOC + (
            ["pptx"] if src in ["md", "markdown", "txt", "html", "docx"] else []
        )
    elif group == "Spreadsheets":
        values = SHEETS + ["pdf"]
    elif group == "Presentations":
        values = "pdf pptx ppt odp png jpg txt".split()
    elif group == "Data":
        values = ["json", "yaml", "yml", "jsonl", "csv", "tsv", "xlsx", "xml"]
    elif group == "Subtitles":
        values = SUBS
    elif group == "Fonts":
        values = ["woff2", "woff"] + (
            ["otf", "ttf"] if src in ("woff", "woff2") else []
        )
    elif group == "Archives":
        values = ARCHIVE
    else:
        values = []
    return [ext for ext in dict.fromkeys(values + ARCHIVE) if ext != src]


class Plan(BaseModel):
    model_config = ConfigDict(extra="forbid", allow_inf_nan=False)
    tool: Literal["convert", "compress", "extract", "transcribe"] = "convert"
    target: str = Field(max_length=12)
    preset: Literal["high", "balanced", "small", "target"] = "balanced"
    megabytes: float = Field(25, gt=0, le=500000)
    resolution: Literal[0, 2160, 1440, 1080, 720, 480, 360] = 0
    fps: Literal[0, 60, 30, 25, 24, 15] = 0
    mute: bool = False
    codec: Literal["h264", "hevc"] = "h264"
    bitrate: Literal[48, 64, 96, 128, 160, 192, 224, 256, 320] = 192
    rate: Literal[0, 8000, 16000, 22050, 24000, 32000, 44100, 48000, 96000] = 0
    channels: Literal[0, 1, 2] = 0
    track: int = Field(1, ge=1, le=128)
    start: float = Field(0, ge=0)
    end: float = Field(0, ge=0)
    normalize: bool = False
    lang: str = Field("auto", pattern="^(auto|[a-z]{2,3})$")
    model: str = Field("medium", max_length=32)
    translate: bool = False
    quality: int = Field(90, ge=10, le=100)
    width: int = Field(0, ge=0, le=16384)
    dpi: Literal[96, 150, 200, 300] = 150
    pages: str = Field("", max_length=150, pattern=r"^[\d, \-]*$")
    ocr: Literal["auto", "always", "never"] = "auto"

    def check(self, record):
        src = record["ext"]
        valid = options(src)
        if self.tool == "compress":
            valid = ["mp4", "mkv"] if record["info"].get("video") else []
        elif self.tool == "extract":
            valid = AUDIO if record["info"].get("tracks") else []
        elif self.tool == "transcribe":
            valid = EXPORTS if record["info"].get("tracks") else []
            if self.model not in whisper_models():
                raise ValueError("Select an available local Whisper model.")
        if self.target not in valid:
            raise ValueError("Select a compatible format for this file.")
        if self.target in AUDIO or self.tool == "transcribe":
            if self.track > len(record["info"].get("tracks", [])):
                raise ValueError("The selected audio track is missing.")
        if self.end and self.end <= self.start:
            raise ValueError("End time must be later than start time.")
        if self.start and self.start >= record["info"].get("duration", 0):
            raise ValueError("Start time is beyond the recording.")
        if (
            self.tool == "compress"
            and self.preset == "target"
            and self.megabytes * 1e6 >= record["size"]
        ):
            raise ValueError("Choose a target smaller than the original file.")
