"""Actual test-only Windows Forms event pipeline, no human readability claim."""
import json, os, shutil, subprocess, sys, tempfile
from pathlib import Path
def main():
    ff=shutil.which("ffmpeg");fp=shutil.which("ffprobe")
    gui=Path("target/release/BugClipCheck-GUI-test.exe").resolve()
    with tempfile.TemporaryDirectory(prefix="BugClipGuiSmoke-") as d:
        root=Path(d);clip=root/"synthetic-ui.mkv";private=root/"private";pic=root/"capture.png"
        subprocess.run([sys.executable,"-B","tools/make_demo.py","--ffmpeg",ff,"--out",str(clip)],check=True,timeout=60)
        child=subprocess.run([str(gui),"--smoke",ff,fp,str(clip),str(private),str(pic)],timeout=240)
        assert child.returncode==0,child.returncode
        assert pic.stat().st_size>500 and (root/"capture-dark-zh.png").stat().st_size>500
        j=json.loads((private/"case-001"/"report.json").read_text());assert j["technical_checks"]=="passed" and len(j["anchors"])==1
        exports=list(root.glob("BugClip-share-*"));assert len(exports)==1
        share=exports[0];assert sorted(p.name for p in share.iterdir())==["clip.mp4","receipt.json"]
        assert 0<(share/"clip.mp4").stat().st_size<=50000
        assert json.loads((share/"receipt.json").read_text())["human_review"]=="user_confirmed"
        print("Native GUI smoke passed: keyboard source-pixel move/resize, 125% scaled geometry, EN/zh-HK theme, explicit test-only attestation; not a human readability judgment")
if __name__=="__main__":main()
