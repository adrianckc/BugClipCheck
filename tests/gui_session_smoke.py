"""Windows-only native hidden GUI session acceptance with original synthetic clips."""
import argparse
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

def sha(p):
    with p.open("rb") as f:
        return hashlib.file_digest(f,"sha256").hexdigest()

def main():
    p=argparse.ArgumentParser()
    p.add_argument("--gui",type=Path,required=True)
    p.add_argument("--ffmpeg",default=shutil.which("ffmpeg"))
    p.add_argument("--ffprobe",default=shutil.which("ffprobe"))
    p.add_argument("--temp-parent",type=Path)
    a=p.parse_args()
    if os.name!="nt":raise SystemExit("Windows native GUI acceptance only")
    gui=a.gui.resolve();cli=gui.parent/"bugclipcheck.exe"
    ff=Path(a.ffmpeg).resolve();fp=Path(a.ffprobe).resolve()
    assert gui.is_file() and cli.is_file() and ff.is_file() and fp.is_file()
    old={x:sha(x) for x in (gui,cli,ff,fp)}
    with tempfile.TemporaryDirectory(prefix="BugClipSessionGui-",dir=a.temp_parent) as owned:
        root=Path(owned).resolve();short=root/"short.mp4";second=root/"second.mp4";demo=root/"demo.mkv"
        for clip,size,duration in ((short,"320x180",12),(second,"640x360",24)):
            subprocess.run([str(ff),"-nostdin","-v","error","-filter_threads","2","-f","lavfi","-i",f"testsrc2=size={size}:rate=8","-t",str(duration),"-an","-c:v","libx264","-preset","ultrafast","-threads","2","-pix_fmt","yuv420p","-n",str(clip)],check=True,timeout=90)
        subprocess.run([sys.executable,"-B",str(Path(__file__).resolve().parents[1]/"tools"/"make_demo.py"),"--ffmpeg",str(ff),"--out",str(demo)],check=True,timeout=90)
        input_hash={x:sha(x) for x in (short,second,demo)}
        spec=root/"smoke.spec.json";out=root/"smoke.json"
        spec.write_text(json.dumps({"ff":str(ff),"fp":str(fp),"ffhash":old[ff],"fphash":old[fp],"clip":str(short),"second":str(second),"demo":str(demo),"folder":str(root)}),encoding="utf-8")
        completed=subprocess.run([str(gui),"--session-smoke",str(spec),str(out)],cwd=gui.parent,timeout=240)
        if completed.returncode:
            error=Path(str(out)+".error.txt")
            # Synthetic-only runner output, never user media.
            raise RuntimeError(error.read_text(encoding="utf-8-sig") if error.exists() else f"GUI smoke exit {completed.returncode}")
        result=json.loads(out.read_text(encoding="utf-8"))
        assert result["passed"]==47 and result["sessionStarts"]==result["sessionClosed"]==9 and result["sessionRequests"]==23
        assert not Path(result["root"]).exists(),"GUI temp directory retained"
        assert all(sha(x)==h for x,h in input_hash.items()),"Synthetic original media changed"
        assert all(sha(x)==h for x,h in old.items()),"Helper or tested binary changed"
        result.pop("root")
        print(json.dumps(result,indent=2))
if __name__=="__main__":main()
