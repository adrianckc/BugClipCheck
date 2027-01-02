"""Linux candidate check: unsupported session must fail before touching output."""
import argparse
import hashlib
import os
import shutil
import subprocess
import tempfile
from pathlib import Path

p=argparse.ArgumentParser()
p.add_argument("--cli",type=Path,required=True)
p.add_argument("--ffmpeg",default=shutil.which("ffmpeg"))
p.add_argument("--ffprobe",default=shutil.which("ffprobe"))
a=p.parse_args()
if os.name=="nt":raise SystemExit("Linux unsupported-path acceptance")
ff=Path(a.ffmpeg).resolve();fp=Path(a.ffprobe).resolve()
def sha(x):
    with x.open("rb") as f:return hashlib.file_digest(f,"sha256").hexdigest()
with tempfile.TemporaryDirectory(prefix="BugClipNoSession-") as tmp:
    d=Path(tmp).resolve();source=d/"not-media.bin";source.write_bytes(b"synthetic guard")
    cancel=d/"cancel";image=d/"never.png"
    import json
    cmd=[str(a.cli.resolve()),"frame-session","--ffmpeg",str(ff),"--ffprobe",str(fp),"--ffmpeg-sha256",sha(ff),"--ffprobe-sha256",sha(fp),"--input",str(source),"--cancel-file",str(cancel)]
    proc=subprocess.run(cmd,input=(json.dumps([0,str(image)])+"\n").encode(),capture_output=True,timeout=30)
    assert proc.returncode!=0 and b"experimental preview session currently requires verified Windows file identity" in proc.stderr,(proc.returncode,proc.stdout,proc.stderr)
    assert not image.exists() and not cancel.exists() and source.read_bytes()==b"synthetic guard"
    print("PASS: Linux session refuses explicitly, no source/output changes.")
