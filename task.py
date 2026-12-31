"""On-demand local tools. Invoked with -I, isolated home and a private working directory."""
import sys, os, json, shutil, zipfile
from pathlib import Path
root = Path(__file__).resolve().parent
sys.path.insert(0, str(root))
work = Path.cwd().resolve()
def report(n, label, **other):
    print("FLUX " + json.dumps(dict(progress=round(n,2),stage=label,**other)), flush=True)
def run(j):
    if j.get("zip"):
        with zipfile.ZipFile(work/"Batch.zip","x",compression=zipfile.ZIP_STORED,allowZip64=True) as z:
            seen = set()
            for i,f in enumerate(j["zip"]):
                p = Path(f)
                name = p.name
                k = 2
                while name.casefold() in seen:
                    name = f"{p.stem} ({k}){p.suffix}"
                    k += 1
                seen.add(name.casefold())
                report(i*98/len(j["zip"]),"Packing results")
                z.write(p, name)
        return work/"Batch.zip"
    from server import documents, media, speech, structured
    from server.catalog import GROUP, AUDIO, VIDEO, ARCHIVE, Plan
    if "export" in j:
        return speech.export(j["export"],j["target"],work)
    p = Plan(**j["plan"])
    p.check(j)
    ext, info, src, target = j["ext"], j["info"], Path(j["src"]), p.target
    group = GROUP.get(ext)
    if p.tool == "transcribe":
        return speech.transcribe(src,work,info,p,report)
    if target in ARCHIVE:
        return structured.archive(src,work,p,j["name"],report)
    if target in AUDIO:
        return media.extract(src,work,info,p,report)
    if target in VIDEO or group=="Video":
        return media.video(src,work,info,p,report)
    # Keep document helpers in a private folder with a normalized name. No adjacent file writes.
    if group in ("Documents","Presentations","Spreadsheets","Data","Subtitles","Fonts","Images"):
        stage = work/"inputs"
        stage.mkdir()
        src = shutil.copyfile(src,stage/("source."+ext))
    if group in ("Documents","Presentations"):
        return documents.document(src,work,p,report)
    if group=="Images":
        return documents.image_convert(src,work,p,report)
    if group in ("Data","Spreadsheets"):
        return structured.convert_data(src,work,p,report)
    if group=="Fonts":
        return structured.font(src,work,p)
    if group=="Subtitles":
        return structured.subtitles(src,work,p)
    raise ValueError("Choose a compatible format.")
if __name__ == "__main__":
    try:
        request = json.loads(sys.stdin.buffer.read())
        report(1,"Starting")
        path = run(request).resolve(strict=True)
        if not path.is_relative_to(work) or not path.is_file() or not path.stat().st_size:
            raise ValueError("This conversion produced no data.")
        report(99,"Finishing",result=str(path))
    except Exception as exc:
        report(0,"Error",error=str(exc)[:420] or type(exc).__name__)
        sys.exit(1)
