"""Original deterministic faux UI; no real recordings, fonts, audio, internet or external packages."""
import argparse, hashlib, json, os, shutil, subprocess, tempfile, unittest
from pathlib import Path

CLI = FF = FP = ROOT = None
W, H, FPS, FRAMES = 256, 128, 8, 24
R = (16, 28, 178, 34)
FONT = {  # original pixel designs, 5 x 7
"E":["11111","10000","10000","11110","10000","10000","11111"],
"R":["11110","10001","10001","11110","10100","10010","10001"],
"O":["01110","10001","10001","10001","10001","10001","01110"],
"4":["00010","00110","01010","10010","11111","00010","00010"],
"2":["01110","10001","00001","00110","01000","10000","11111"],
" ":["00000"]*7}
def paints(n):
    a=bytearray(W*H)
    for y in range(H):
        for x in range(W):
            a[y*W+x] = 24 if y<20 else (48 if y<70 else 32+((x*3+y*7+n*23)%97))
    for i,c in enumerate("ERROR 42"):
        for dy,line in enumerate(FONT[c]):
            for dx,p in enumerate(line):
                if p=="1":
                    for yy in range(3):
                        st=(31+dy*3+yy)*W+20+i*20+dx*3
                        a[st:st+3]=b"\xe8"*3
    for yy in range(6):
        st=(56+yy)*W+16
        a[st:st+2*n+2]=bytes([208])*(2*n+2)
    if n==FRAMES-1:  # unique last-frame marker in the title bar
        for y in range(4,16):a[y*W+4:y*W+16]=b"\xe0"*12
    return bytes(a)
def call(argv,data=None):
    return subprocess.run([str(s) for s in argv],input=data,stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=90)
def ok(argv,data=None):
    p=call(argv,data); assert p.returncode==0,(p.returncode,p.stderr.decode(errors="replace"));return p.stdout
def dg(p): return hashlib.sha256(Path(p).read_bytes()).hexdigest()
def probe(p):
    return json.loads(ok([FP,"-v","error","-show_entries","format=duration:stream=codec_name,pix_fmt,nb_frames,width,height","-of","json",p]))
def frame(p,at=None):
    a=[FF,"-v","error","-threads","2","-i",p]
    if at is not None:a+=["-ss",str(at)]
    a+=["-frames:v","1","-filter_threads","2","-vf","scale=iw:ih:flags=accurate_rnd+bitexact:out_range=full,format=rgb24","-pix_fmt","rgb24","-f","rawvideo","-threads","1","-"]
    return ok(a)
def bytecrop(rgb):
    x,y,w,h=R
    return b"".join(rgb[((y+row)*W+x)*3:((y+row)*W+x+w)*3] for row in range(h))
def run(out,*inputs,budget=2_000_000,at=1,reg=None,extra=()):
    return call([CLI,"--ffmpeg",FF,"--ffprobe",FP,"--out",out,"--max-bytes",budget,"--at",at,"--region",reg or ",".join(map(str,R)),*extra,"--",*inputs])
class Cases(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp=tempfile.TemporaryDirectory(dir=ROOT)
        cls.home=Path(cls.tmp.name)
        cls.raw=cls.home/"original & check [1].mkv"
        cls.copy=cls.home/"-friendly clip.mp4"
        gray=b"".join(paints(i) for i in range(FRAMES))
        ok([FF,"-v","error","-f","rawvideo","-pix_fmt","gray","-s",f"{W}x{H}","-r",FPS,"-i","pipe:0","-filter_threads","2","-an","-c:v","ffv1","-threads","2",cls.raw],gray)
        ok([FF,"-v","error","-threads","2","-i",cls.raw,"-filter_threads","2","-pix_fmt","yuv420p","-c:v","libx264","-an","-crf","14","-threads","2",cls.copy])
        cls.audio=cls.home/"muted.mkv"
        ok([FF,"-v","error","-threads","2","-i",cls.raw,"-f","lavfi","-i","anullsrc=r=16000:cl=mono","-t","3","-map","0:v:0","-map","1:a:0","-c:v","copy","-c:a","pcm_s16le",cls.audio])
    @classmethod
    def tearDownClass(cls):cls.tmp.cleanup()
    def out(self):return self.home/self._testMethodName
    def test_byte_copy_exact_boundary(self):
        src=self.copy; expected=dg(src);out=self.out();res=run(out,src,budget=src.stat().st_size)
        self.assertEqual(res.returncode,0,res.stderr);c=out/"case-001"
        self.assertEqual(dg(c/"clip.mp4"),expected);self.assertEqual(dg(src),expected)
        self.assertEqual((c/"before.png").read_bytes(),(c/"after.png").read_bytes())
        report=json.loads((c/"report.json").read_text());self.assertEqual((report["mode"],report["attempts"]),("byte-copy",0))
    def test_encode_and_independent_reference_pixels(self):
        expected=dg(self.raw);out=self.out();budget=50_000
        res=run(out,self.raw,budget=budget);self.assertEqual(res.returncode,0,res.stderr)
        c=out/"case-001";f=c/"clip.mp4";meta=probe(f);rep=json.loads((c/"report.json").read_text())
        self.assertLessEqual(f.stat().st_size,budget);self.assertEqual(f.stat().st_size,rep["output_bytes"]);self.assertEqual(rep["mode"],"encode")
        self.assertEqual([s["codec_name"] for s in meta["streams"]],["h264"]);self.assertEqual(meta["streams"][0]["pix_fmt"],"yuv420p")
        self.assertEqual(int(meta["streams"][0]["nb_frames"]),FRAMES);self.assertAlmostEqual(float(meta["format"]["duration"]),3.0,places=2)
        for clip,png in [(self.raw,"before.png"),(f,"after.png")]:
            expected_crop=bytecrop(frame(clip,at=1))
            got=frame(c/png)
            self.assertEqual(len(got),R[2]*R[3]*3);self.assertGreater(max(got)-min(got),150)
            self.assertEqual(hashlib.sha256(got).digest(),hashlib.sha256(expected_crop).digest())
        self.assertEqual(dg(self.raw),expected)
        self.assertNotIn(str(self.home), (c/"review.html").read_text(encoding="utf-8"));self.assertEqual(rep["readability"],"human_review_required")
        self.assertFalse(any(p.name.startswith(".working") for p in out.iterdir()))
    def test_remux_without_reencode(self):
        out=self.out();src=self.home/"wrapped.mkv"
        ok([FF,"-v","error","-i",self.copy,"-map","0:v:0","-c","copy",src])
        res=run(out,src);self.assertEqual(res.returncode,0,res.stderr);c=out/"case-001"
        self.assertEqual(json.loads((c/"report.json").read_text())["mode"],"remux")
        self.assertEqual(frame(c/"clip.mp4",1),frame(src,1))
    def test_damaged_payload_fails(self):
        out=self.out();src=self.home/"damaged.mp4"
        data=bytearray(self.copy.read_bytes());i=data.index(b"mdat");n=int.from_bytes(data[i-4:i],"big")
        data[i+4:i-4+n]=bytes(n-8);src.write_bytes(data)
        self.assertEqual(run(out,src).returncode,1);self.assertEqual(list(out.iterdir()),[])
    def test_encoded_last_frame_marker(self):
        out=self.out();res=run(out,self.raw,budget=50_000);self.assertEqual(res.returncode,0,res.stderr)
        f=out/"case-001"/"clip.mp4";r=json.loads((out/"case-001"/"report.json").read_text())
        self.assertEqual((r["source_decoded_frames"],r["output_decoded_frames"]),(FRAMES,FRAMES))
        for clip in (self.raw,f):
            last=frame(clip,(FRAMES-1)/FPS);prev=frame(clip,(FRAMES-2)/FPS)
            # This bright marker exists on the final decoded frame only.
            self.assertGreater(last[(10*W+10)*3],180);self.assertLess(prev[(10*W+10)*3],60)
    def test_multiple_anchors_approval_receipt_and_hash(self):
        out=self.out();r=run(out,self.raw,budget=50000,extra=["--anchor","2.875;4,4,12,12"])
        self.assertEqual(r.returncode,0,r.stderr);case=out/"case-001";rep=json.loads((case/"report.json").read_text())
        self.assertEqual([x["frame_index"] for x in rep["anchors"]],[8,23]);self.assertTrue(all(abs(x["source_pts_seconds"]-x["candidate_pts_seconds"])<0.005 for x in rep["anchors"]))
        self.assertEqual(rep["source_sha256"],dg(self.raw));self.assertEqual(rep["candidate_sha256"],dg(case/"clip.mp4"))
        self.assertGreater(frame(case/"after-02.png")[0],160);self.assertEqual(rep["readability"],"human_review_required")
        self.assertIn("Anchor 2", (case/"review.html").read_text(encoding="utf-8"))
        share=self.home/"approved";forbidden=self.home/"not-approved"
        self.assertNotEqual(call([CLI,"approve","--case",case,"--share-out",forbidden,"--confirm-reviewed","no"]).returncode,0);self.assertFalse(forbidden.exists())
        self.assertEqual(call([CLI,"approve","--case",case,"--share-out",share,"--confirm-reviewed","yes"]).returncode,0)
        self.assertEqual(sorted(x.name for x in share.iterdir()),["clip.mp4","receipt.json"]);self.assertEqual(dg(share/"clip.mp4"),dg(case/"clip.mp4"))
        receipt=(share/"receipt.json").read_text();self.assertNotIn(str(case),receipt);self.assertNotIn(rep["source_sha256"],receipt);self.assertNotIn(rep["candidate_sha256"],receipt)
        self.assertEqual(json.loads(receipt)["human_review"],"user_confirmed")
        with (case/"clip.mp4").open("ab") as f:f.write(b"changed")
        self.assertNotEqual(call([CLI,"approve","--case",case,"--share-out",forbidden,"--confirm-reviewed","yes"]).returncode,0);self.assertFalse(forbidden.exists())
    def test_color_edges_narrow_crop_exact_full_rgb(self):
        src=self.home/"chroma-edges.mp4"
        # Distinct saturated color blocks with odd-origin edges and a small boundary
        # ROI; original pixels generated from a deterministic mathematical pattern.
        palette=((255,0,12),(0,38,244),(12,240,32),(235,185,4),(119,32,199))
        raw=bytes(k for y in range(H) for x in range(W)
                    for k in palette[((x+3)//5+2*((y+1)//7))%len(palette)])
        ok([FF,"-v","error","-f","rawvideo","-pix_fmt","rgb24","-s",f"{W}x{H}","-r","8","-i","pipe:0",
            "-filter_threads","2","-an","-c:v","libx264","-pix_fmt","yuv420p","-crf","0","-threads","2",src],raw*8)
        out=self.out();r=run(out,src,at=.125,reg="18,20,12,12",extra=["--anchor","0.875;22,16,14,12"])
        self.assertEqual(r.returncode,0,r.stderr);case=out/"case-001"
        report=json.loads((case/"report.json").read_text())
        for anchor in report["anchors"]:
            x,y,w,h=anchor["region"]
            for clip,key in ((src,"before"),(case/"clip.mp4","after")):
                whole=frame(clip,at=anchor["source_pts_seconds"])
                oracle=b"".join(whole[((y+row)*W+x)*3:((y+row)*W+x+w)*3] for row in range(h))
                png=case/anchor[key];self.assertEqual(png.read_bytes()[25],2)
                actual=frame(png)
                self.assertEqual(actual,oracle,(key,anchor["frame_index"],hashlib.sha256(actual).hexdigest(),hashlib.sha256(oracle).hexdigest()))
    def test_missing_helper_and_wrong_role_fail_without_output(self):
        out=self.out()
        missing=self.home/"missing-helper.exe"
        self.assertNotEqual(call([CLI,"doctor","--ffmpeg",missing,"--ffprobe",FP]).returncode,0)
        self.assertNotEqual(call([CLI,"doctor","--ffmpeg",FP,"--ffprobe",FP]).returncode,0)
        res=call([CLI,"--ffmpeg",missing,"--ffprobe",FP,"--out",out,"--max-bytes",50000,"--at",1,"--region",",".join(map(str,R)),"--",self.raw])
        self.assertEqual(res.returncode,2);self.assertFalse(out.exists())
    def test_helper_doctor_and_changed_hash_guard(self):
        d=call([CLI,"doctor","--ffmpeg",FF,"--ffprobe",FP]);self.assertEqual(d.returncode,0,d.stderr)
        j=json.loads(d.stdout);self.assertTrue(j["supported"]);self.assertEqual(j["ffmpeg_sha256"],dg(FF));self.assertEqual(j["ffprobe_sha256"],dg(FP))
        out=self.out();self.assertNotEqual(run(out,self.raw,extra=["--ffmpeg-sha256","0"*64]).returncode,0);self.assertFalse(out.exists())
    def test_native_frame_preview(self):
        png=self.home/"source-preview.png"
        d=call([CLI,"frame","--ffmpeg",FF,"--ffprobe",FP,"--input",self.raw,"--at",1.125,"--image",png]);self.assertEqual(d.returncode,0,d.stderr)
        j=json.loads(d.stdout);self.assertEqual((j["width"],j["height"],j["frame"]),(W,H,9))
        self.assertEqual(frame(png),frame(self.raw,1.125))
        before=dg(png);self.assertNotEqual(call([CLI,"frame","--ffmpeg",FF,"--ffprobe",FP,"--input",self.raw,"--at",0,"--image",png]).returncode,0);self.assertEqual(dg(png),before)
    def test_muting_and_tag_stripping(self):
        src=self.home/"tagged.mp4";ok([FF,"-v","error","-i",self.audio,"-map","0:v:0","-map","0:a:0","-c:v","libx264","-pix_fmt","yuv420p","-c:a","aac","-metadata","title=FAKE_PRIVATE_SENTINEL","-threads","2",src])
        out=self.out();r=run(out,src,extra=["--audio","mute","--metadata","strip"]);self.assertEqual(r.returncode,0,r.stderr)
        c=out/"case-001"/"clip.mp4";self.assertEqual([x["codec_name"] for x in probe(c)["streams"]],["h264"]);self.assertNotIn(b"FAKE_PRIVATE_SENTINEL",c.read_bytes())
        self.assertNotIn(b"FAKE_PRIVATE_SENTINEL",(out/"case-001"/"report.json").read_bytes())
    def test_two_pass_byte_cap(self):
        out=self.out();r=run(out,self.raw,budget=50000,extra=["--encode-mode","two-pass"]);self.assertEqual(r.returncode,0,r.stderr)
        case=out/"case-001";self.assertLessEqual((case/"clip.mp4").stat().st_size,50000);self.assertEqual(set(p.name for p in case.iterdir()),{"before.png","after.png","clip.mp4","report.json","review.html"})
    def test_late_cancel_aborts_private_case(self):
        import time
        out=self.out();marker=self.home/"cancel.flag";argv=[CLI,"--ffmpeg",FF,"--ffprobe",FP,"--out",out,"--max-bytes","50000","--at","1","--region",",".join(map(str,R)),"--cancel-file",marker,"--",self.raw,self.copy]
        child=subprocess.Popen([str(x) for x in argv],stdout=subprocess.PIPE,stderr=subprocess.PIPE)
        deadline=time.monotonic()+2
        while not out.exists() and time.monotonic()<deadline:time.sleep(.002)
        marker.write_text("cancel");stdout,stderr=child.communicate(timeout=10)
        self.assertEqual(child.returncode,130,(stdout,stderr));self.assertFalse(any(x.name.startswith(".working") for x in out.iterdir()))
        self.assertFalse((out/"case-002").exists())
    def test_vfr_presentation_alignment(self):
        src=self.home/"variable.mkv"
        ok([FF,"-v","error","-i",self.raw,"-vf","setpts=PTS+floor(N/3)*125","-fps_mode","passthrough","-c:v","ffv1","-threads","2",src])
        out=self.out();r=run(out,src,budget=60000,at=1,extra=["--anchor","2.0;4,4,12,12"])
        self.assertEqual(r.returncode,0,r.stderr);j=json.loads((out/"case-001"/"report.json").read_text());self.assertEqual(j["source_decoded_frames"],FRAMES)
        self.assertTrue(all(abs(a["source_pts_seconds"]-a["candidate_pts_seconds"])<=.005 for a in j["anchors"]))
    def test_reject_network_spelling_without_open(self):
        out=self.out();p=r"\\invalid.invalid\share\not-real.mp4" if os.name=="nt" else "//invalid.invalid/share/not-real.mp4"
        self.assertEqual(run(out,p).returncode,1);self.assertEqual(list(out.iterdir()),[])
    def test_silent_audio_preserved(self):
        out=self.out();res=run(out,self.audio,budget=200_000);self.assertEqual(res.returncode,0,res.stderr)
        self.assertEqual([s["codec_name"] for s in probe(out/"case-001"/"clip.mp4")["streams"]],["h264","aac"])
    def test_overlimit_mp4_is_not_copied(self):
        out=self.out();budget=self.copy.stat().st_size-1;res=run(out,self.copy,budget=budget)
        self.assertEqual(res.returncode,0,res.stderr);r=json.loads((out/"case-001"/"report.json").read_text())
        self.assertEqual(r["mode"],"encode");self.assertLessEqual(r["output_bytes"],budget)
    def test_no_overwrite_existing_dir(self):
        out=self.out();out.mkdir();sentinel=out/"my-untouched.txt";sentinel.write_text("keep")
        self.assertEqual(run(out,self.copy).returncode,2);self.assertEqual(list(out.iterdir()),[sentinel]);self.assertEqual(sentinel.read_text(),"keep")
    def test_reject_impossible_budget(self):
        out=self.out();self.assertEqual(run(out,self.raw,budget=5).returncode,1);self.assertEqual(list(out.iterdir()),[])
    def test_invalid_region(self):
        out=self.out();self.assertEqual(run(out,self.copy,reg="250,0,200,100").returncode,1);self.assertEqual(list(out.iterdir()),[])
    def test_invalid_time(self):
        out=self.out();self.assertEqual(run(out,self.copy,at=3).returncode,1);self.assertEqual(list(out.iterdir()),[])
    def test_reject_corrupt_isolate_batch_duplicate(self):
        out=self.out();broken=self.home/"not a clip.mp4";broken.write_bytes(b"not media")
        res=run(out,broken,self.copy,self.copy,self.raw);self.assertEqual(res.returncode,1,res.stderr);self.assertEqual(sorted(p.name for p in out.iterdir()),["case-002","case-004"])
    def test_reject_nonfinite_before_writing(self):
        out=self.out();self.assertEqual(run(out,self.copy,at="nan").returncode,2);self.assertFalse(out.exists())
if __name__=="__main__":
    p=argparse.ArgumentParser();p.add_argument("--cli",required=True);p.add_argument("--ffmpeg",default=shutil.which("ffmpeg"));p.add_argument("--ffprobe",default=shutil.which("ffprobe"));p.add_argument("--temp-parent")
    a=p.parse_args();CLI=str(Path(a.cli).resolve());FF=str(Path(a.ffmpeg).resolve());FP=str(Path(a.ffprobe).resolve());ROOT=a.temp_parent
    unittest.main(argv=["e2e"],verbosity=2)
