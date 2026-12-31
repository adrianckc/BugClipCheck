"""Reproducible bounded diagnostic workload, not competitor or human-legibility benchmark."""
import argparse, hashlib, json, os, shutil, subprocess, time, statistics
from pathlib import Path
import tempfile, sys
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"tests"))
from e2e import FONT
def back(w,h):
    # Synthetic terminal-like display, deterministic fine 7-px/14-px text + lines.
    im=bytearray([27])*(w*h)
    for y in range(44,h-20,22):
        for x in range(12,w-130,154):
            msg="ERROR 42"
            for i,c in enumerate(msg):
                for dy,row in enumerate(FONT[c]):
                    for dx,p in enumerate(row):
                        if p=="1":
                            start=(y+dy*2)*w+x+i*12+dx*2
                            im[start:start+2]=b"\xdb"*2;im[start+w:start+w+2]=b"\xdb"*2
    return im
def fixture(ff,out,w,h,secs,fps,motion):
    base=back(w,h);cmd=[ff,"-nostdin","-v","error","-f","rawvideo","-pix_fmt","gray","-s",f"{w}x{h}","-r",str(fps),"-i","pipe:0","-an","-c:v","ffv1","-threads","2","-n",str(out)]
    with subprocess.Popen(cmd,stdin=subprocess.PIPE,stderr=subprocess.PIPE) as p:
        try:
            for i in range(secs*fps):
                frame=bytearray(base); yy=h-30;xx=16+(i*11)%(w-80)
                for y in range(14):frame[(yy+y)*w+xx:(yy+y)*w+xx+40]=bytes([220])*40
                if motion:
                    # A small changing status pane; deterministic, no copied assets.
                    for y in range(100,140):
                        row=bytes(60+(i*7+x*5+y*3)%120 for x in range(220));frame[y*w+w-240:y*w+w-20]=row
                p.stdin.write(frame)
            p.stdin.close();error=p.stderr.read();code=p.wait(timeout=60)
            if code:raise RuntimeError(error.decode(errors="replace"))
        finally:
            if p.poll() is None:p.kill()
def run(a):
    return subprocess.run([str(x) for x in a],stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=240)
def main():
    q=argparse.ArgumentParser();q.add_argument("--cli",required=True);q.add_argument("--ffmpeg",required=True);q.add_argument("--ffprobe",required=True);q.add_argument("--out",required=True);q.add_argument("--repeat",type=int,default=2);q.add_argument("--tight",action="store_true");a=q.parse_args()
    root=Path(a.out).resolve();root.mkdir(exist_ok=False);rows=[]
    for name,w,h,t,fps,motion in [("720p_static",1280,720,12,12,False),("1080p_scroll_status",1920,1080,12,12,True)]:
        source=root/(name+".mkv");fixture(a.ffmpeg,source,w,h,t,fps,motion);cap=max(100000,source.stat().st_size//(50 if a.tight else 5))
        for i in range(a.repeat):
            out=root/f"{name}-{i}";start=time.perf_counter();r=run([a.cli,"--ffmpeg",a.ffmpeg,"--ffprobe",a.ffprobe,"--max-bytes",cap,"--at","1","--region","12,44,96,16","--anchor",f"{t-1};12,44,96,16","--out",out,"--",source]);elapsed=time.perf_counter()-start;rep={}
            if r.returncode==0:
                rep=json.loads((out/"case-001"/"report.json").read_text());assert rep["output_bytes"]<=cap and rep["source_decoded_frames"]==t*fps and rep["output_decoded_frames"]==t*fps
            rows.append({"fixture":name,"run":i+1,"w":w,"h":h,"seconds":t,"fps":fps,"source_bytes":source.stat().st_size,"cap":cap,"output_bytes":rep.get("output_bytes"),"mode":rep.get("mode"),"frames":rep.get("output_decoded_frames"),"wall_s":round(elapsed,3),"exit":r.returncode})
            print(rows[-1],flush=True)
            if r.returncode:print(r.stderr.decode(errors="replace"),flush=True)
    (root/"benchmark.json").write_text(json.dumps(rows,indent=2),encoding="utf-8")
if __name__=="__main__":main()
