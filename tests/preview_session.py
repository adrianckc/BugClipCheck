"""Windows-only, synthetic CLI preview-session regression checks (no GUI)."""
import argparse
import hashlib
import json
import os
import shutil
import subprocess
import tempfile
from pathlib import Path

def sha(p):
    with p.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()

def main():
    a=argparse.ArgumentParser()
    for name in ("cli","ffmpeg","ffprobe","temp-parent"):
        a.add_argument("--"+name,required=True)
    x=a.parse_args()
    cli,ff,fp=map(lambda s:Path(s).resolve(),(x.cli,x.ffmpeg,x.ffprobe))
    parent=Path(x.temp_parent).resolve()
    if os.name!="nt":raise SystemExit("Windows-only file-identity experiment")
    passed=[]
    def assert_case(name, valid):
        assert valid,name
        passed.append(name)
    with tempfile.TemporaryDirectory(prefix="preview-session-",dir=parent) as tmp:
        root=Path(tmp).resolve()
        assert root.is_relative_to(parent)
        src=root/"source.mp4"
        subprocess.run([str(ff),"-nostdin","-v","error","-filter_threads","2","-f","lavfi","-i","testsrc2=size=320x180:rate=8","-t","3","-an","-c:v","libx264","-threads","2","-preset","ultrafast","-pix_fmt","yuv420p","-n",str(src)],check=True,timeout=60)
        original=src.read_bytes()
        fh,ph=sha(ff),sha(fp)
        counter=0
        def args(source=src,ffhash=fh):
            return [str(cli),"--ffmpeg",str(ff),"--ffprobe",str(fp),"--ffmpeg-sha256",ffhash,
                    "--ffprobe-sha256",ph,"--input",str(source)]
        def launch(source=src,ffhash=fh):
            nonlocal counter
            counter+=1
            cancel=root/f"cancel-{counter}"
            cmd=args(source,ffhash)
            cmd[1:1]=["frame-session"]
            p=subprocess.Popen(cmd+["--cancel-file",str(cancel)],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
            return p,cancel
        def req(p,at,img):
            p.stdin.write((json.dumps([at,str(img)])+"\n").encode())
            p.stdin.flush()
            return p.stdout.readline()
        def finish(p,expected=True):
            if p.stdin and not p.stdin.closed:p.stdin.close()
            err=p.stderr.read()
            code=p.wait(timeout=60)
            assert (code==0)==expected,(code,err)
            return err
        def reject(p,img,raw):
            p.stdin.write(raw);p.stdin.flush()
            finish(p,False)
            assert not img.exists(),img
        p,cancel=launch()
        for i,at in enumerate([0.0,1.01,0.0,2.01,1.01]):
            im=root/f"session-{i}.png";ref=root/f"normal-{i}.png"
            res=req(p,at,im);assert res
            cmd=args();cmd[1:1]=["frame"]
            b=subprocess.run(cmd+["--at",str(at),"--image",str(ref)],capture_output=True,check=True,timeout=60)
            assert_case(f"exact normal vs session preview {i}",json.loads(res)==json.loads(b.stdout) and sha(im)==sha(ref))
        finish(p)
        assert_case("source bytes unchanged",src.read_bytes()==original)
        # Source replacement even with identical content and restored modification time.
        for mode in ("modified_same_size","replace_identical"):
            working=root/f"{mode}.mp4";working.write_bytes(original)
            p,_=launch(working);first=root/f"{mode}-first.png";assert req(p,0.0,first)
            stamp=working.stat()
            if mode=="modified_same_size":
                modified=bytearray(original);modified[-1]^=1
                working.write_bytes(modified)
                os.utime(working,ns=(stamp.st_atime_ns,stamp.st_mtime_ns))
            else:
                repl=root/"replacement.mp4";repl.write_bytes(original)
                os.utime(repl,ns=(stamp.st_atime_ns,stamp.st_mtime_ns));os.replace(repl,working)
            after=root/f"{mode}-after.png"
            assert_case(mode+" fails before new frame",not req(p,1.0,after) and not after.exists())
            finish(p,False)
        # Explicit cancel between requests; no partial preview output.
        p,cancel=launch();assert req(p,0,root/"cancel-first.png")
        cancel.write_text("cancel");after=root/"cancel-after.png"
        assert_case("cancel marker rejects later preview",not req(p,1,after) and not after.exists());finish(p,False)
        for label,raw in [("bad JSON",b"bad\n"),("too many fields",b"[1,2,3]\n"),("oversize",b" "*32769+b"\n"),("incomplete",b"[1")]:
            p,_=launch();img=root/f"reject-{len(passed)}.png"
            reject(p,img,raw);assert_case(label+" rejected",True)
        for label,at,out in [("negative time",-1,root/"neg.png"),("outside clip",100,root/"past.png"),("bad extension",0,root/"image.txt"),("existing path",0,root/"session-0.png")]:
            p,_=launch();before=sha(out) if out.exists() else None
            assert_case(label+" rejected",not req(p,at,out));finish(p,False)
            assert (sha(out) if out.exists() else None)==before
        p,_=launch(ffhash="0"*64)
        end=root/"untrusted.png"
        assert_case("helper fingerprint must match",not req(p,0,end) and not end.exists());finish(p,False)
        p,_=launch()
        with src.open("r+b") as writer:
            target=root/"writer.png"
            assert_case("live writer denies preview",not req(p,0,target) and not target.exists())
        finish(p,False)
        assert_case("original synthetic source hash preserved",src.read_bytes()==original)
    print(json.dumps({"passed":len(passed),"checks":passed},indent=2))

if __name__=="__main__":main()

