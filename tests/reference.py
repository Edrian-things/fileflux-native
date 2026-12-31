"""Restore the verified legacy baselines for local Native comparison tests."""
from pathlib import Path
import json, shutil
root = Path(__file__).resolve().parents[1]
qa = root / "qa"
qa.mkdir(exist_ok=True)
for name, count in (("original.json",7),("long-reference.json",1)):
    src = root / "reports" / name
    expected = json.loads(src.read_text(encoding="utf8"))
    assert len(expected)==count and all(len(x["sha"])==64 for x in expected)
    if not (qa / name).exists():
        shutil.copyfile(src,qa / name)
    print(f"Ready: {name} ({count} reference runs)")
