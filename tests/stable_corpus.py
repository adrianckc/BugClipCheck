"""72 deterministic preflight cases from 24 original synthetic sources. CPU-only, sequential.

No downloaded media, music, fonts, real recordings or user data. Oracle hashes are
computed from independent full RGB decode and Python crop, never from report values.
The final/previous marker thresholds test the frozen synthetic visual event only,
not human-readable text or pixel perfection. Script exits nonzero for any failure.
"""
import argparse, hashlib, json, math, os, shutil, statistics, subprocess, tempfile, time
from pathlib import Path
from dataclasses import dataclass

@dataclass(frozen=True)
class Fixture:
    name:str;w:int;h:int;fps:int;secs:int
    codec:str="ffv1";ext:str="mkv";motion:bool=False;vfr:bool=False
    audio:bool=False;mute:bool=False;strip:bool=False;two:bool=False;tag:bool=False;fine:bool=False

CASES=[
    Fixture("lowres_plain",256,128,8,3),
    Fixture("lowres_cursor",256,128,8,3,motion=True),
    Fixture("vga_smalltext",640,360,6,2,fine=True),
    Fixture("720_static",1280,720,6,2),
    Fixture("1080_static",1920,1080,6,2),
    Fixture("4k_short",3840,2160,4,2,fine=True),
    Fixture("720_fine_text",1280,720,6,2,fine=True,motion=True),
    Fixture("1080_ui_motion",1920,1080,6,2,motion=True),
    Fixture("720_vfr",1280,720,8,2,vfr=True),
    Fixture("1080_vfr",1920,1080,6,2,vfr=True,motion=True),
    Fixture("pcm_silent",640,360,8,3,audio=True),
    Fixture("aac_silent",1280,720,6,2,codec="libx264",ext="mp4",audio=True),
    Fixture("mute_pcm",640,360,8,3,audio=True,mute=True),
    Fixture("strip_ordinary_tag",640,360,8,3,codec="libx264",ext="mp4",strip=True,tag=True),
    Fixture("h264_in_mkv",640,360,8,3,codec="libx264"),
    Fixture("vp8_webm",640,360,6,2,codec="libvpx",ext="webm"),
    Fixture("vp9_webm",640,360,6,2,codec="libvpx-vp9",ext="webm",motion=True),
    Fixture("quicktime_wrapper",640,360,8,3,codec="libx264",ext="mov"),
    Fixture("two_pass_720",1280,720,6,3,two=True,motion=True),
    Fixture("sparse_2fps",640,360,2,6),
    Fixture("fast_30fps",640,360,30,2,motion=True),
    Fixture("30sec_ui",640,360,4,30,motion=True,fine=True),
    Fixture("60sec_720",1280,720,2,60,fine=True),
    Fixture("180sec_sparse",320,160,2,180,motion=True),
]
PIXELS={"E":("11111","10000","11110","10000","10000","10000","11111"),
"R":("11110","10001","10001","11110","10100","10010","10001"),
"O":("01110","10001","10001","10001","10001","10001","01110"),
"4":("00010","00110","01010","10010","11111","00010","00010"),
"2":("01110","10001","00001","00110","01000","10000","11111"),
" ":("00000",)*7}
def static_screen(c):
    b=bytearray([24])*(c.w*c.h); scale=1 if c.fine else 2
    for y in range(30,c.h-25,scale*11+4):
        for x in range(16,c.w-100,scale*54):
            for i,ch in enumerate("ERROR 42"):
                for yi,line in enumerate(PIXELS[ch]):
                    for xi,value in enumerate(line):
                        if value=="1":
                            start=(y+yi*scale)*c.w+x+i*6*scale+xi*scale
                            for yy in range(scale):b[start+yy*c.w:start+yy*c.w+scale]=bytes([222])*scale
    return b
def frame(c,b,n):
    a=bytearray(b)
    if n==c.fps*c.secs-1:
        # Marker occupies [4:16,4:16] only at the known final frame.
        for y in range(4,16):a[y*c.w+4:y*c.w+16]=bytes([224])*12
    if c.motion:
        x=(n*17)%(c.w-32)
        for y in range(c.h-18,c.h-8):a[y*c.w+x:y*c.w+x+20]=bytes([180])*20
    return a
def sha(path):
    h=hashlib.sha256()
    with Path(path).open("rb") as f:
        for chunk in iter(lambda:f.read(131072),b""):h.update(chunk)
    return h.hexdigest()
def proc(cmd,timeout=180):
    result=subprocess.run([str(v) for v in cmd],stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=timeout)
    if result.returncode:raise RuntimeError(result.stderr.decode("utf-8","replace")[-1000:])
    return result.stdout
def fixture(ff,path,c):
    b=static_screen(c)
    a=[ff,"-nostdin","-v","error","-n","-filter_threads","2","-f","rawvideo","-pix_fmt","gray","-s",f"{c.w}x{c.h}","-r",str(c.fps),"-i","pipe:0"]
    if c.audio:a+=["-f","lavfi","-i","anullsrc=r=16000:cl=mono","-map","0:v:0","-map","1:a:0","-shortest","-c:a","aac" if c.ext=="mp4" else "pcm_s16le"]
    else:a+=["-an"]
    if c.vfr:a+=["-vf","setpts=PTS+floor(N/3)","-fps_mode","passthrough"]
    a+=["-c:v",c.codec,"-threads","2"]
    if c.codec=="libx264":a+=["-pix_fmt","yuv420p","-preset","veryfast","-crf","13"]
    if c.codec.startswith("libvpx"):a+=["-pix_fmt","yuv420p","-deadline","realtime","-cpu-used","6","-b:v","250k"]
    if c.tag:a+=["-metadata","title=SYNTHETIC_PRIVATE_NOTE"]
    a += [path]
    result=subprocess.Popen([str(x) for x in a],stdin=subprocess.PIPE,stderr=subprocess.PIPE)
    try:
        for i in range(c.fps*c.secs):result.stdin.write(frame(c,b,i))
        result.stdin.close();error=result.stderr.read();code=result.wait(timeout=120)
        if code:raise RuntimeError(error.decode(errors="replace"))
    finally:
        if result.poll() is None:result.kill();result.wait()
def metadata(fp,path):
    return json.loads(proc([fp,"-v","error","-threads","2","-show_entries","stream=codec_type,codec_name,width,height,pix_fmt:format=duration","-of","json",path]))
def timestamps(fp,path):
    d=json.loads(proc([fp,"-v","error","-threads","2","-select_streams","v:0","-show_entries","frame=best_effort_timestamp_time","-of","json",path]))
    ts=[float(x["best_effort_timestamp_time"]) for x in d["frames"]];base=ts[0]
    return [v-base for v in ts]
def rgb(ff,path,index):
    return proc([ff,"-nostdin","-v","error","-xerror","-threads","2","-i",path,"-an","-map","0:v:0","-filter_threads","2","-vf",f"select=eq(n\\,{index}),scale=iw:ih:flags=accurate_rnd+bitexact:out_range=full,format=rgb24","-fps_mode","passthrough","-frames:v","1","-c:v","rawvideo","-threads","1","-pix_fmt","rgb24","-f","rawvideo","-"])
def crop(full,w,r):
    x,y,rw,rh=r
    return b"".join(full[((y+dy)*w+x)*3:((y+dy)*w+x+rw)*3] for dy in range(rh))
def png_rgb(ff,path):
    return proc([ff,"-nostdin","-v","error","-xerror","-threads","1","-i",path,"-frames:v","1","-c:v","rawvideo","-threads","1","-pix_fmt","rgb24","-f","rawvideo","-"])
def pixel_oracle(full,expected,actual,fixture,variant,side,index,box):
    if actual==expected:return
    delta=[abs(a-b) for a,b in zip(actual,expected)]
    mismatches=sum(x!=0 for x in delta)
    first=next((i for i,v in enumerate(delta) if v),None)
    # Synthetic evidence only. Do not include filesystem paths or image contents.
    diagnostic={"fixture":fixture,"variant":variant,"anchor_frame":index,"side":side,"roi":box,
                "full_rgb_sha256":hashlib.sha256(full).hexdigest(),
                "oracle_crop_sha256":hashlib.sha256(expected).hexdigest(),
                "actual_crop_sha256":hashlib.sha256(actual).hexdigest(),
                "expected_bytes":len(expected),"actual_bytes":len(actual),
                "channel_mismatches":mismatches,"max_abs_channel_diff":max(delta,default=0),
                "first_mismatch_sample":first,
                "expected_mean":round(statistics.mean(expected),4) if expected else None,
                "actual_mean":round(statistics.mean(actual),4) if actual else None}
    print("PIXEL_DIAGNOSTIC "+json.dumps(diagnostic,separators=(",",":")),flush=True)
    raise AssertionError("pixel crop oracle "+side+" frame "+str(index))
def require(ok,what):
    if not ok:raise AssertionError(what)
def run_case(cli,ff,fp,src,c,source_meta,source_times,src_hash,variant,cap,folder):
    n=c.secs*c.fps
    primary=min(n-2,max(0,n//3));primary_time=source_times[primary];final_time=source_times[-1]
    roi=(16,28,96,36);last_roi=(4,4,12,12)
    out=folder/f"private-{variant}"
    args=[cli,"--ffmpeg",ff,"--ffprobe",fp,"--max-bytes",cap,"--at",format(primary_time,".6f"),"--region",",".join(map(str,roi)),
          "--anchor",format(final_time,".6f")+";"+",".join(map(str,last_roi)),"--audio","mute" if c.mute else "keep",
          "--metadata","strip" if c.strip else "preserve","--encode-mode","two-pass" if c.two else "fast","--out",out,"--",src]
    start=time.perf_counter();proc(args,timeout=240);elapsed=time.perf_counter()-start
    case=out/"case-001";target=case/"clip.mp4"
    r=json.loads((case/"report.json").read_text(encoding="utf-8"))
    actual=target.stat().st_size
    require(0<actual<=cap and actual==r["output_bytes"],"actual byte cap")
    require(r["readability"]=="human_review_required" and r["review_state"]=="PRIVATE_CANDIDATE","human gate")
    require(r["source_sha256"]==src_hash and sha(src)==src_hash and r["candidate_sha256"]==sha(target),"source/candidate SHA")
    require(r["source_decoded_frames"]==n and r["output_decoded_frames"]==n,"decoded count")
    meta=metadata(fp,target);vs=[v for v in meta["streams"] if v["codec_type"]=="video"];au=[v for v in meta["streams"] if v["codec_type"]=="audio"]
    require(len(vs)==1 and (vs[0]["codec_name"],vs[0]["pix_fmt"],vs[0]["width"],vs[0]["height"])==("h264","yuv420p",c.w,c.h),"codec/pixel/size")
    require(len(au)==int(c.audio and not c.mute) and (not au or au[0]["codec_name"]=="aac"),"audio presence")
    require(abs(float(meta["format"]["duration"])-float(source_meta["format"]["duration"]))<=.25,"duration")
    times=timestamps(fp,target)
    require(len(times)==len(source_times)==n and all(abs(a-b)<=.005 for a,b in zip(source_times,times)),"complete PTS")
    a=r["anchors"]
    require([z["frame_index"] for z in a]==[primary,n-1] and all(abs(z["candidate_pts_seconds"]-times[z["frame_index"]])<=.005 and abs(z["source_pts_seconds"]-source_times[z["frame_index"]])<=.005 for z in a),"anchor indices/PTS")
    # Independently decode full RGB and crop in Python; compare paired crops at each anchor.
    for z,idx,box in zip(a,(primary,n-1),(roi,last_roi)):
        for clip,key in ((src,"before"),(target,"after")):
            whole=rgb(ff,clip,idx);require(len(whole)==c.w*c.h*3,"decoded RGB frame size")
            oracle=crop(whole,c.w,box);image=case/z[key];actual_crop=png_rgb(ff,image)
            require(image.read_bytes()[25]==2,"review PNG must be packed RGB")
            pixel_oracle(whole,oracle,actual_crop,c.name,variant,key,idx,box)
    last=png_rgb(ff,case/a[-1]["after"])
    prev=crop(rgb(ff,target,n-2),c.w,last_roi)
    require(statistics.mean(last)>170 and statistics.mean(prev)<90,"final/penultimate marker")
    require(len(list(case.glob("before*.png")))==2 and len(list(case.glob("after*.png")))==2,"paired crop count")
    require(not any(p.name.startswith(".working") for p in out.iterdir()),"no staged output")
    # Explicit synthetic test attestation, not an actual human's judgement.
    denied=folder/f"denied-{variant}";q=subprocess.run([str(x) for x in [cli,"approve","--case",case,"--share-out",denied,"--confirm-reviewed","no"]],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,timeout=15)
    require(q.returncode!=0 and not denied.exists(),"no false approval")
    share=folder/f"share-{variant}";proc([cli,"approve","--case",case,"--share-out",share,"--confirm-reviewed","yes"],timeout=30)
    require(sorted(p.name for p in share.iterdir())==["clip.mp4","receipt.json"],"share allowlist")
    require(sha(share/"clip.mp4")==sha(target),"share bytes")
    receipt=(share/"receipt.json").read_text()
    require(src_hash not in receipt and r["candidate_sha256"] not in receipt and src.name not in receipt and "SYNTHETIC_PRIVATE_NOTE" not in receipt,"receipt privacy")
    if c.strip and c.tag:require(b"SYNTHETIC_PRIVATE_NOTE" not in target.read_bytes(),"ordinary tag removed")
    return {"fixture":c.name,"w":c.w,"h":c.h,"fps":c.fps,"nominal_seconds":c.secs,"variant":variant,"source_bytes":src.stat().st_size,
            "max_bytes":cap,"output_bytes":actual,"frames":n,"anchors":2,"mode":r["mode"],"wall_preflight_seconds":round(elapsed,3),
            "result":"pass"}
def main():
    q=argparse.ArgumentParser();q.add_argument("--cli",required=True);q.add_argument("--ffmpeg",default=shutil.which("ffmpeg"));q.add_argument("--ffprobe",default=shutil.which("ffprobe"));q.add_argument("--temp-parent");q.add_argument("--results");q.add_argument("--only",action="append");q.add_argument("--without-large",action="store_true");a=q.parse_args()
    cli,ff,fp=[str(Path(p).resolve()) for p in (a.cli,a.ffmpeg,a.ffprobe)]
    # Show actual binaries' version strings; never reveal helper paths.
    print("MEDIA_HELPERS "+json.dumps({"ffmpeg":proc([ff,"-version"]).decode("utf-8","replace").splitlines()[0],"ffprobe":proc([fp,"-version"]).decode("utf-8","replace").splitlines()[0]}),flush=True)
    rows=[]
    chosen=[c for c in CASES if (not a.only or c.name in a.only) and (not a.without_large or (c.w<3840 and c.secs<=30))]
    for c in chosen:
        with tempfile.TemporaryDirectory(prefix="BugClipCorpus-",dir=a.temp_parent) as d:
            folder=Path(d).resolve();src=folder/("synthetic-"+c.name+"."+c.ext)
            try:
                fixture(ff,src,c);sm=metadata(fp,src);ts=timestamps(fp,src);h=sha(src);require(len(ts)==c.fps*c.secs,"oracle source count")
                t=float(sm["format"]["duration"])
                # Predeclared feasible caps for these sparse UI fixtures; still require actual byte length.
                tight=max(60000,int(t*(max(24000,c.w*c.h*c.fps*.045)/8 + (12000 if c.audio and not c.mute else 0))*1.4))
                caps=[("tight",tight),("middle",tight*2),("roomy",max(tight*4,src.stat().st_size))]
            except Exception as e:
                rows.append({"fixture":c.name,"variant":"fixture","result":"fail","reason":str(e)[:220]});print(c.name,"fixture FAIL",str(e),flush=True);continue
            for variant,cap in caps:
                try:r=run_case(cli,ff,fp,src,c,sm,ts,h,variant,cap,folder)
                except Exception as e:r={"fixture":c.name,"variant":variant,"result":"fail","reason":str(e)[:220]}
                rows.append(r);print(c.name,variant,r["result"],r.get("wall_preflight_seconds",""),r.get("reason",""),flush=True)
                if a.results:Path(a.results).write_text(json.dumps(rows,indent=2)+"\n",encoding="utf-8")
    # Never publish failing raw diagnostics/paths from a real workload; this uses synthetic cases and
    # the successful published evidence contains only numerical case summaries.
    if a.results:Path(a.results).write_text(json.dumps(rows,indent=2)+"\n",encoding="utf-8")
    passed=sum(r["result"]=="pass" for r in rows)
    print(f"{passed}/{len(rows)} cap-and-anchor cases passed; {len(chosen)} distinct sources",flush=True)
    if not chosen or passed!=len(chosen)*3 or any(r["result"]!="pass" for r in rows):raise SystemExit(1)
if __name__=="__main__":main()
