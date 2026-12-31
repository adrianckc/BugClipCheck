"""Generate an original silent fixture. Reuses the deterministic bitmap, not any external asset."""
import argparse, importlib.util, subprocess
from pathlib import Path
src=Path(__file__).resolve().parents[1]/"tests"/"e2e.py"
spec=importlib.util.spec_from_file_location("sample_pixels",src)
demo=importlib.util.module_from_spec(spec);spec.loader.exec_module(demo)
def main():
    p=argparse.ArgumentParser();p.add_argument("--ffmpeg",required=True);p.add_argument("--out",required=True)
    a=p.parse_args();ff=Path(a.ffmpeg);out=Path(a.out).absolute()
    if not ff.is_absolute() or not ff.is_file() or out.exists():p.error("select an absolute FFmpeg executable and a new output file")
    raw=b"".join(demo.paints(n) for n in range(demo.FRAMES))
    subprocess.run([str(ff),"-nostdin","-v","error","-n","-f","rawvideo","-pix_fmt","gray","-s",f"{demo.W}x{demo.H}","-r",str(demo.FPS),"-i","pipe:0","-an","-c:v","ffv1","-threads","2","-f","matroska",str(out)],input=raw,check=True,timeout=90)
if __name__=="__main__":main()
