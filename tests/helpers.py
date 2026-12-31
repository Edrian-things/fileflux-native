import sys,os,subprocess,json,uuid
from pathlib import Path
from PIL import Image
import pymupdf
root = Path(__file__).resolve().parents[1]
qa=root/"qa"
env={**os.environ,"FILEFLUX_DATA":str(qa/"helpers"),"HF_HUB_OFFLINE":"1"}
src=qa/"fixtures"
src.mkdir(exist_ok=True)
(src/"demo.CSV").write_text("Name,Size\nA,1\nB,2\n")
(src/"demo.SRT").write_text("1\n00:00:00,000 --> 00:00:01,000\nExample\n\n")
(src/"test.txt").write_text("A local document test.")
pdf=pymupdf.open()
page=pdf.new_page()
page.insert_text((25,50),"Document test. Read the quick brown fox.")
pdf.save(src/"Test.pdf")
pdf.close()
Image.new("RGB",(128,64),"red").save(src/"sample.png")
def invoke(data):
    wd=qa/"helpers"/uuid.uuid4().hex
    wd.mkdir(parents=True)
    p=subprocess.run([sys.executable,"-I","-B","-X","utf8",root/"task.py"],cwd=wd,env=env,input=json.dumps(data).encode(),capture_output=True,timeout=180)
    events=[json.loads(x[5:]) for x in p.stdout.splitlines() if x.startswith(b"FLUX ")]
    assert p.returncode==0 and events and "result" in events[-1],(events[-1:] or p.stderr[-350:])
    out=Path(events[-1]["result"])
    assert out.stat().st_size
    return out
for name,target in [("demo.CSV","xlsx"),("demo.SRT","vtt"),("test.txt","pdf"),("Test.pdf","docx"),("sample.png","webp"),("sample.png","zip"),("test.txt","docx"),("voice.wav","srt")]:
    p=(qa if name=="voice.wav" else src)/name
    a=p.stat()
    tool="transcribe" if name=="voice.wav" else "convert"
    data=dict(name=p.name,src=str(p),ext=p.suffix[1:].lower(),size=a.st_size,plan=dict(tool=tool,target=target,model="medium",lang="en"),info={"tracks":[{"codec":"pcm_s16le","channels":1}],"duration":8.65} if tool=="transcribe" else {})
    out=invoke(data)
    assert p.stat().st_mtime_ns==a.st_mtime_ns
    print(name,target,out.stat().st_size,flush=True)
    if tool=="transcribe":
        review=json.loads((out.parent/"speech.json").read_text("utf8"))
        assert review["segments"] and "fox" in out.read_text("utf8").lower()
        review["segments"][0]["text"]="New caption"
        for t in ["srt","vtt","docx","pdf","txt","json"]:
            result=invoke({"export":review,"target":t})
            if t=="txt":assert "New caption" in result.read_text("utf8")
            print("Edit",t,result.stat().st_size,flush=True)
