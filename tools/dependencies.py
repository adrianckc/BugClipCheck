"""Generate reproducible lockfile inventory, no machine paths, no vulnerability assertion."""
import argparse,json,tomllib
from pathlib import Path
p=argparse.ArgumentParser();p.add_argument("--lock",default="Cargo.lock");p.add_argument("--out",required=True);a=p.parse_args()
src=tomllib.loads(Path(a.lock).read_text(encoding="utf-8"))
items=[]
for x in src["package"]:
    items.append({k:x[k] for k in ("name","version","source","checksum","dependencies") if k in x})
data={"kind":"Cargo.lock dependency inventory","scope":"locked graph including target/development resolution; not a CVE audit","packages":items,"external_runtime":["User-supplied trusted FFmpeg and FFprobe (not distributed)","Windows .NET Framework for optional GUI"]}
Path(a.out).write_text(json.dumps(data,indent=2)+"\n",encoding="utf-8")
