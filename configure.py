"""Freeze the installed FileFlux routes for zero-cost app startup."""
from pathlib import Path
import json, os
root = Path(__file__).resolve().parent
os.environ["FILEFLUX_DATA"] = str(root/"qa"/"config")
from server.catalog import GROUP, options, ARCHIVE, VIDEO, AUDIO, IMAGES, EXPORTS, LOSSLESS, Plan, whisper_models
from server.media import INPUT, FF
cfg = dict(group=GROUP, routes={x:options(x) for x in GROUP}, archives=ARCHIVE, video=VIDEO, audio=AUDIO,
           images=IMAGES, exports=EXPORTS, lossless=LOSSLESS, models=list(whisper_models()),
           default=Plan(target="mp4",tool="compress").model_dump(), input=INPUT, ff=FF[1:])
(root/"media"/"formats.json").write_text(json.dumps(cfg,ensure_ascii=False),encoding="utf8")
