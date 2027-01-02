"""Build allowlisted artifact; no FFmpeg, user clips, private output or smoke test executable."""
import argparse, hashlib, subprocess, sys, zipfile,tomllib
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
def sha(data):return hashlib.sha256(data).hexdigest()
def main():
    p=argparse.ArgumentParser();p.add_argument("--cli",required=True);p.add_argument("--gui",required=True);p.add_argument("--ffmpeg",required=True);p.add_argument("--out",type=Path,required=True);a=p.parse_args()
    version=tomllib.loads((ROOT/"Cargo.toml").read_text(encoding="utf-8"))["package"]["version"]
    reported=subprocess.check_output([str(Path(a.cli).resolve()),"--version"],text=True,timeout=10).strip()
    if reported!=f"BugClipCheck {version}":raise SystemExit("CLI version mismatch")
    out=a.out.absolute();out.mkdir(parents=True,exist_ok=False)
    demo=out/"example.mkv"
    subprocess.run([sys.executable,"-B",str(ROOT/"tools/make_demo.py"),"--ffmpeg",a.ffmpeg,"--out",str(demo)],check=True)
    items=("README.md","README.zh-HK.md","LICENSE-APACHE","LICENSE-MIT","docs/RESEARCH.md","docs/VALIDATION.md","docs/SESSION-EXPERIMENT.md","docs/GUI-SESSION-EXPERIMENT.md","docs/DEPENDENCIES.json","docs/gui-preflight.png","docs/gui-preflight-dark-zh.png","docs/demo-review.png","docs/STABLE_CORPUS.json")
    files={n:(ROOT/n).read_bytes() for n in items}
    files["example.mkv"]=demo.read_bytes();files["bugclipcheck.exe"]=Path(a.cli).read_bytes();files["BugClipCheck-GUI.exe"]=Path(a.gui).read_bytes()
    files["SHA256SUMS.txt"]="".join(f"{sha(files[n])}  {n}\n" for n in sorted(files)).encode()
    dest=out/f"BugClipCheck-{version}-windows-x64.zip"
    with zipfile.ZipFile(dest,"x",compression=zipfile.ZIP_DEFLATED) as z:
        for n,b in sorted(files.items()):
            info=zipfile.ZipInfo(n,(1980,1,1,0,0,0));info.compress_type=zipfile.ZIP_DEFLATED;z.writestr(info,b)
    with zipfile.ZipFile(dest) as z:
        assert z.testzip() is None and set(z.namelist())==set(files)
        for n,b in files.items():assert z.read(n)==b,n
    demo.unlink()
    checksum=f"{sha(dest.read_bytes())}  {dest.name}\n";(out/(dest.name+".sha256")).write_text(checksum,encoding="ascii");print(checksum,end="")
if __name__=="__main__":main()
