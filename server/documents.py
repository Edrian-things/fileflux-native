"""Local document, office, image and text routes. Only read files staged for this job."""

import io
import re
import subprocess
from functools import lru_cache
from zipfile import ZIP_DEFLATED, ZipFile

from .catalog import GROUP, IMAGES, OFFICE, OFFICE_DOC, PANDOC
from .media import HIDDEN


def run(args):
    result = subprocess.run(
        args, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=900, **HIDDEN
    )
    if result.returncode:
        msg = (result.stderr or result.stdout).decode(errors="replace")[-260:]
        raise ValueError("Conversion failed. Check the source format. " + msg)


def office(src, target, out):
    if not OFFICE.is_file():
        raise ValueError(
            "The private LibreOffice runtime is missing. See FileFlux README."
        )
    out.mkdir(parents=True, exist_ok=True)
    profile = out / "office-profile"
    user = profile / "user"
    user.mkdir(parents=True, exist_ok=True)
    config = user / "registrymodifications.xcu"
    if not config.exists():
        config.write_text(
            """<?xml version="1.0" encoding="UTF-8"?>
<oor:items xmlns:oor="http://openoffice.org/2001/registry">
<item oor:path="/org.openoffice.Office.Common/Security/Scripting"><prop oor:name="MacroSecurityLevel" oor:op="fuse"><value>3</value></prop></item>
<item oor:path="/org.openoffice.Office.Common/Misc"><prop oor:name="UseSystemFileDialog" oor:op="fuse"><value>false</value></prop></item>
</oor:items>""",
            encoding="utf8",
        )
    filt = {
        "txt": "txt:Text (encoded):UTF8",
        "docx": "docx:MS Word 2007 XML",
        "xlsx": "xlsx:Calc MS Excel 2007 XML",
        "csv": "csv:Text - txt - csv (StarCalc):44,34,76",
        "pptx": "pptx:Impress MS PowerPoint 2007 XML",
    }.get(target, target)
    run(
        [
            OFFICE,
            "-env:UserInstallation=" + profile.as_uri(),
            "--headless",
            "--norestore",
            "--nodefault",
            "--nolockcheck",
            "--convert-to",
            filt,
            "--outdir",
            out,
            src,
        ]
    )
    result = out / (src.stem + "." + target)
    if not result.exists() or not result.stat().st_size:
        raise ValueError(
            "Office could not open this document. Check its format and whether it is password protected."
        )
    return result


def pandoc(src, target, out):
    out.mkdir(parents=True, exist_ok=True)
    dest = out / ("document." + target)
    names = {
        "txt": "plain",
        "htm": "html",
        "md": "gfm",
        "tex": "latex",
        "markdown": "markdown",
        "epub": "epub",
    }
    ext = src.suffix[1:]
    read = names.get(ext, ext)
    if ext == "txt":
        # Preserve line breaks and escape markdown syntax in plain text.
        data = src.read_text(encoding="utf-8-sig", errors="replace")
        import html

        src = out / "plain-input.html"
        src.write_text(
            "<p>" + html.escape(data).replace("\n", "<br/>") + "</p>", encoding="utf8"
        )
        read = "html"
    run(
        [
            PANDOC,
            "--sandbox",
            "--from",
            read,
            "--to",
            names.get(target, target),
            "--standalone",
            "--wrap=none",
            "-o",
            dest,
            src,
        ]
    )
    return dest


def document(src, out, p, report):
    s = src.suffix[1:]
    target = p.target
    report(12, "Reading document")
    if GROUP[s] == "Presentations":
        if target in ("jpg", "png", "txt"):
            pdf = office(src, "pdf", out / "pdf")
            return pdf_convert(pdf, out, p, report)
        return office(src, target, out)
    if s == "pdf":
        return pdf_convert(src, out, p, report)
    if s in (
        "md",
        "markdown",
        "epub",
        "tex",
        "rst",
        "fb2",
        "org",
        "html",
        "htm",
        "txt",
    ):
        if target in ("pdf", "odt", "rtf", "doc"):
            src = pandoc(src, "docx", out / "text")
            return office(src, target, out)
        return pandoc(src, target, out)
    if target in OFFICE_DOC:
        return office(src, target, out)
    if s != "docx":
        src = office(src, "docx", out / "staging")
    return pandoc(src, target, out)


def to_docx(text, dest):
    from docx import Document
    from docx.shared import Pt

    doc = Document()
    doc.styles["Normal"].font.size = Pt(11)
    for j, page in enumerate(text):
        if j:
            doc.add_page_break()
        for block in page.split("\n\n"):
            doc.add_paragraph(
                re.sub(r"[\x00-\x08\x0b-\x0c\x0e-\x1f]", "", block.strip())
            )
    doc.save(dest)
    return dest


@lru_cache(maxsize=1)
def ocr_model():
    from rapidocr import RapidOCR

    return RapidOCR()


def recognize(im):
    import numpy as np

    im = im.convert("RGB")
    im.thumbnail((2500, 2500))
    result = ocr_model()(np.asarray(im)[:, :, ::-1].copy())
    return "\n".join(result.txts or [])


def parse_pages(spec, count):
    if not spec.strip():
        return list(range(count))
    pages = []
    for part in spec.split(","):
        m = re.fullmatch(r"\s*(\d+)\s*(?:-\s*(\d+))?\s*", part)
        if not m:
            raise ValueError("Use page numbers like 1, 3-5.")
        a = int(m[1])
        b = int(m[2] or a)
        if a < 1 or b < a or b > count:
            raise ValueError(f"Choose pages between 1 and {count}.")
        pages.extend(range(a - 1, b))
    return list(dict.fromkeys(pages))


def raster(page, dpi):
    from PIL import Image

    if page.rect.width * page.rect.height * (dpi / 72) ** 2 > 65000000:
        raise ValueError("This PDF page is too large. Choose a lower DPI.")
    pix = page.get_pixmap(dpi=dpi, alpha=False)
    return Image.frombytes("RGB", (pix.width, pix.height), pix.samples)


def pdf_convert(src, out, p, report):
    import pymupdf

    target = p.target
    with pymupdf.open(src) as pdf:
        if pdf.needs_pass:
            raise ValueError("Open an unprotected PDF to convert it.")
        pages = parse_pages(p.pages, len(pdf))
        n = len(pages)
        if not n:
            raise ValueError("No PDF pages found.")
        if target in IMAGES or target == "pptx":
            if target == "pptx":
                from pptx import Presentation
                from pptx.util import Inches

                deck = Presentation()
                rect = pdf[pages[0]].rect
                aspect = min(8, max(0.125, rect.width / rect.height))
                deck.slide_width = Inches(10 if aspect > 1 else aspect * 10)
                deck.slide_height = Inches(10 if aspect <= 1 else 10 / aspect)
            for j, num in enumerate(pages):
                report(5 + j * 90 / n, f"Rendering page {j + 1} of {n}")
                im = raster(pdf[num], p.dpi)
                if target == "pptx":
                    slide = deck.slides.add_slide(deck.slide_layouts[6])
                    buf = io.BytesIO()
                    im.save(buf, "PNG")
                    buf.seek(0)
                    factor = min(
                        deck.slide_width / im.width, deck.slide_height / im.height
                    )
                    w, h = int(im.width * factor), int(im.height * factor)
                    slide.shapes.add_picture(
                        buf,
                        (deck.slide_width - w) // 2,
                        (deck.slide_height - h) // 2,
                        w,
                        h,
                    )
                else:
                    page_file = out / f"page-{num + 1:04d}.{target}"
                    im.save(page_file, quality=p.quality)
            if target == "pptx":
                dest = out / "presentation.pptx"
                deck.save(dest)
                return dest
            if n == 1:
                return page_file
            return pack_pages(out, target)
        if target in ("xlsx", "csv"):
            rows = []
            for j, num in enumerate(pages):
                page = pdf[num]
                report(5 + 85 * j / n, f"Extracting table {j + 1} of {n}")
                tables = page.find_tables().tables
                if tables:
                    for table in tables:
                        rows.extend(table.extract())
                else:
                    text = page.get_text(sort=True)
                    if p.ocr == "always" or (not text.strip() and p.ocr == "auto"):
                        text = recognize(raster(page, 180))
                    rows.extend([re.split(r"\s{2,}|\t", v) for v in text.splitlines()])
            if not rows:
                raise ValueError("No readable table or text found.")
            from .structured import save_rows

            return save_rows(rows, target, out)
        texts = []
        did_ocr = False
        for j, num in enumerate(pages):
            page = pdf[num]
            txt = page.get_text(sort=True).strip()
            if p.ocr == "always" or (
                p.ocr == "auto" and len(txt) < 5 and page.get_images()
            ):
                report(8 + 65 * j / n, f"Recognizing text · page {j + 1} of {n}")
                recognized = recognize(raster(page, 200))
                if recognized:
                    txt = recognized
                    did_ocr = True
            texts.append(txt)
    if target == "txt":
        if not any(texts):
            raise ValueError("No text detected. Try Always OCR.")
        dest = out / "text.txt"
        dest.write_text("\n\n".join(texts), encoding="utf8")
        return dest
    report(77, "Building editable document")
    word = out / "document.docx"
    if not did_ocr:
        try:
            from pdf2docx import Converter

            converter = Converter(str(src))
            try:
                converter.convert(str(word), pages=pages, multi_processing=False)
            finally:
                converter.close()
            from docx import Document

            obj = Document(word)
            if any(texts) and not (
                obj.tables or any(para.text.strip() for para in obj.paragraphs)
            ):
                raise ValueError("Empty output")
        except Exception:
            if not any(texts):
                raise ValueError(
                    "Cannot extract editable text from this PDF. Try Always OCR."
                )
            to_docx(texts, word)
    else:
        to_docx(texts, word)
    if target == "docx":
        return word
    return (office if target in OFFICE_DOC else pandoc)(word, target, out / "formatted")


def pack_pages(out, target):
    dest = out / "pages.zip"
    with ZipFile(dest, "w", ZIP_DEFLATED) as archive:
        for page in sorted(out.glob("*." + target)):
            archive.write(page, page.name)
    return dest


def image_convert(src, out, p, report):
    from PIL import Image, ImageOps, ImageSequence
    from pillow_heif import register_heif_opener

    register_heif_opener()
    report(10, "Decoding image")
    with Image.open(src) as image:
        im = ImageOps.exif_transpose(image)
        t = p.target
        dest = out / ("image." + t)
        if t in ("txt", "docx"):
            report(35, "Recognizing text")
            text = recognize(im)
            if not text:
                raise ValueError("No readable text found in the image.")
            if t == "docx":
                return to_docx([text], dest)
            dest.write_text(text, encoding="utf-8")
            return dest

        def prepared(frame):
            frame = frame.convert("RGBA")
            if p.width and p.width != frame.width:
                height = max(1, round(frame.height * p.width / frame.width))
                if p.width * height > 65000000:
                    raise ValueError("Choose a smaller image size.")
                frame = frame.resize((p.width, height), Image.Resampling.LANCZOS)
            if t in ("jpg", "jpeg", "pdf", "bmp"):
                bg = Image.new("RGB", frame.size, "white")
                bg.paste(frame, mask=frame.getchannel("A"))
                return bg
            return frame

        report(45, "Encoding " + t.upper())
        if (
            t in ("gif", "webp", "tiff", "tif", "pdf")
            and getattr(image, "n_frames", 1) > 1
        ):
            frames = []
            durations = []
            for frame in ImageSequence.Iterator(image):
                frames.append(prepared(frame))
                durations.append(frame.info.get("duration", 100))
                if len(frames) * frames[0].width * frames[0].height > 250000000:
                    raise ValueError(
                        "Too many frames for a single image. Choose a smaller size."
                    )
            kwargs = dict(save_all=True, append_images=frames[1:])
            if t in ("gif", "webp"):
                kwargs.update(loop=0, duration=durations)
            frames[0].save(dest, quality=p.quality, **kwargs)
        elif t == "ico":
            frame = ImageOps.contain(prepared(im), (256, 256))
            bg = Image.new("RGBA", (256, 256))
            bg.paste(frame, ((256 - frame.width) // 2, (256 - frame.height) // 2))
            bg.save(dest, sizes=[(n, n) for n in (16, 24, 32, 48, 64, 128, 256)])
        else:
            prepared(im).save(dest, quality=p.quality, resolution=float(p.dpi))
    return dest
