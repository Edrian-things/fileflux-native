import csv
import json
import re
import shutil
import tarfile
import zipfile
from pathlib import PurePosixPath

from .catalog import ARCHIVE, GROUP
from .documents import office


def make_records(rows):
    if not rows:
        return []
    keys = []
    for i, col in enumerate(rows[0]):
        key = str(col or "Field " + str(i + 1))
        while key in keys:
            key += "_"
        keys.append(key)
    return [dict(zip(keys, row)) for row in rows[1:]]


def table(obj):
    if isinstance(obj, dict):
        if len(obj) == 1 and isinstance(next(iter(obj.values())), list):
            return table(next(iter(obj.values())))
        obj = [obj]
    if not isinstance(obj, list):
        obj = [obj]
    if obj and all(isinstance(r, list) for r in obj):
        return obj
    wrapped = [r if isinstance(r, dict) else {"value": r} for r in obj]
    keys = list(dict.fromkeys(k for row in wrapped for k in row))

    def scalar(x):
        return json.dumps(x, ensure_ascii=False) if isinstance(x, (list, dict)) else x

    return [keys] + [[scalar(row.get(k, "")) for k in keys] for row in wrapped]


def save_rows(rows, t, out):
    dest = out / ("table." + t)

    def clean(x):
        if isinstance(x, str) and x.lstrip().startswith(("=", "+", "@", "-")):
            return "'" + x
        return x

    if t in ("csv", "tsv"):
        with dest.open("w", encoding="utf-8-sig", newline="") as f:
            csv.writer(f, delimiter="," if t == "csv" else "\t").writerows(
                [clean(x) for x in row] for row in rows
            )
    else:
        from openpyxl import Workbook

        book = Workbook(write_only=True)
        sheet = book.create_sheet("Data")
        for row in rows:
            sheet.append([clean(x) for x in row])
        book.save(dest)
    return dest


def convert_data(src, out, p, report):
    import xmltodict
    import yaml

    s, t = src.suffix[1:], p.target
    report(20, "Reading table or structured data")
    if GROUP[s] == "Spreadsheets":
        if s not in ("csv", "tsv") and t in ("xlsx", "xls", "ods", "pdf"):
            return office(src, t, out)
        if s in ("csv", "tsv"):
            with src.open(encoding="utf-8-sig", newline="") as f:
                rows = list(csv.reader(f, delimiter="," if s == "csv" else "\t"))
        else:
            from openpyxl import load_workbook

            if s != "xlsx":
                src = office(src, "xlsx", out / "source")
            book = load_workbook(src, read_only=True, data_only=True)
            rows = list(book.worksheets[0].values)
            book.close()
        if t in ("xls", "ods", "pdf"):
            return office(save_rows(rows, "xlsx", out), t, out / "converted")
        obj = make_records(rows)
    else:
        text = src.read_text("utf-8-sig")
        if s == "xml":
            obj = xmltodict.parse(text, disable_entities=True)
        elif s in ("yaml", "yml"):
            obj = yaml.safe_load(text)
        elif s in ("jsonl", "ndjson"):
            obj = [json.loads(line) for line in text.splitlines() if line.strip()]
        else:
            obj = json.loads(text)
        if t in ("csv", "tsv", "xlsx"):
            rows = table(obj)
    report(70, "Writing " + t.upper())
    if t in ("csv", "tsv", "xlsx"):
        return save_rows(rows, t, out)
    dest = out / ("data." + t)
    obj = json.loads(json.dumps(obj, ensure_ascii=False, default=str, allow_nan=False))
    if t in ("yaml", "yml"):
        text = yaml.safe_dump(obj, allow_unicode=True, sort_keys=False)
    elif t == "jsonl":
        text = "\n".join(
            json.dumps(v, ensure_ascii=False)
            for v in (obj if isinstance(obj, list) else [obj])
        )
    elif t == "xml":

        def safe(v):
            if isinstance(v, list):
                return {"item": [safe(x) for x in v]}
            if isinstance(v, dict):
                return {
                    "key_" + str(k)
                    if str(k).isdigit()
                    else re.sub(r"[^a-zA-Z0-9_.-]", "_", str(k)): safe(x)
                    for k, x in v.items()
                }
            return v

        text = xmltodict.unparse({"data": safe(obj)}, pretty=True)
    else:
        text = json.dumps(obj, indent=2, ensure_ascii=False)
    dest.write_text(text, encoding="utf-8")
    return dest


def subtitles(src, out, p):
    import pysubs2

    s = pysubs2.load(str(src), encoding="utf-8-sig", fps=25)
    dest = out / ("captions." + p.target)
    if p.target == "txt":
        dest.write_text("\n".join(line.plaintext for line in s), encoding="utf8")
    elif p.target == "json":
        dest.write_text(
            json.dumps(
                [
                    {
                        "start": line.start / 1000,
                        "end": line.end / 1000,
                        "text": line.plaintext,
                    }
                    for line in s
                ],
                ensure_ascii=False,
                indent=2,
            ),
            encoding="utf8",
        )
    else:
        s.save(str(dest))
    return dest


def font(src, out, p):
    from fontTools.ttLib import TTFont

    f = TTFont(src)
    ext = p.target
    outlines = "otf" if f.sfntVersion == "OTTO" else "ttf"
    if ext in ("ttf", "otf") and ext != outlines:
        raise ValueError(
            "This font uses "
            + outlines.upper()
            + " outlines. Choose "
            + outlines.upper()
            + " or a web font."
        )
    f.flavor = ext if ext in ("woff", "woff2") else None
    dest = out / ("font." + ext)
    f.save(str(dest))
    f.close()
    return dest


def archive(src, out, p, name, report):
    """Repack ordinary files only. Member names never become disk paths."""
    import py7zr
    from py7zr.io import BytesIOFactory

    dest = out / ("packed." + p.target)
    group = src.suffix[1:].lower()
    if group not in ARCHIVE:
        entries = [(name, src)]
    else:
        entries = []
        scratch = out / "members"
        scratch.mkdir()
        size = 0

        def add(key, n, handle):
            nonlocal size
            key = key.replace("\\", "/")
            path = PurePosixPath(key)
            if path.is_absolute() or ".." in path.parts or ":" in key or not path.name:
                raise ValueError("This archive contains an unsafe path.")
            size += n
            if size > 1500000000 or len(entries) >= 10000:
                raise ValueError(
                    "Repacking supports up to 1.5 GB of expanded data and 10,000 files."
                )
            temp = scratch / str(len(entries))
            with temp.open("wb") as output:
                shutil.copyfileobj(handle, output, 1024 * 1024)
            if temp.stat().st_size != n:
                raise ValueError("Archive member could not be read completely.")
            entries.append((str(path), temp))

        report(10, "Reading archive")
        if group == "zip":
            with zipfile.ZipFile(src) as z:
                for a in z.infolist():
                    if not a.is_dir():
                        with z.open(a) as f:
                            add(a.filename, a.file_size, f)
        elif group == "7z":
            with py7zr.SevenZipFile(src) as z:
                files = [a for a in z.list() if not a.is_directory]
                if sum(a.uncompressed for a in files) > 350000000:
                    raise ValueError("7Z repacking supports up to 350 MB expanded.")
                factory = BytesIOFactory(350000000)
                z.extractall(factory=factory)
                for a in files:
                    handle = factory.get(a.filename)
                    handle.seek(0)
                    add(a.filename, a.uncompressed, handle)
        else:
            with tarfile.open(src) as z:
                for a in z:
                    if a.isfile():
                        with z.extractfile(a) as f:
                            add(a.name, a.size, f)
    report(53, "Packing " + p.target.upper())
    if not entries:
        raise ValueError("This archive contains no regular files.")
    if p.target == "zip":
        with zipfile.ZipFile(dest, "w", zipfile.ZIP_DEFLATED, allowZip64=True) as z:
            for key, file in entries:
                z.write(file, key)
    elif p.target == "7z":
        with py7zr.SevenZipFile(dest, "w") as z:
            for key, file in entries:
                z.write(file, key)
    else:
        mode = {"tar": "w", "tgz": "w:gz", "tbz2": "w:bz2", "txz": "w:xz"}[p.target]
        with tarfile.open(dest, mode) as z:
            for key, file in entries:
                z.add(file, arcname=key, recursive=False)
    return dest
