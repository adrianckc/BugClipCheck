"""Validate generated candidate ZIP and safely extract exact matching binaries."""
import argparse, hashlib, json, re, stat, zipfile
from pathlib import Path

def sha(b):return hashlib.sha256(b).hexdigest()
p=argparse.ArgumentParser()
p.add_argument("archive",type=Path)
p.add_argument("--source-cli",type=Path,required=True)
p.add_argument("--source-gui",type=Path,required=True)
p.add_argument("--out",type=Path,required=True)
a=p.parse_args()
assert not a.out.exists(),"new extraction directory required"
digest=sha(a.archive.read_bytes())
assert (a.archive.with_name(a.archive.name+".sha256")).read_text().split()[0]==digest
with zipfile.ZipFile(a.archive) as z:
    assert z.testzip() is None
    names=z.namelist();assert len(names)==len(set(n.casefold() for n in names))
    for i in z.infolist():
        n=i.filename
        assert not n.startswith("/") and not re.match(r"^[A-Za-z]:",n) and "\\" not in n and all(x not in (".","..","") for x in n.split("/"))
        assert not stat.S_ISLNK(i.external_attr>>16)
    checksums={n:h for h,n in (line.split("  ",1) for line in z.read("SHA256SUMS.txt").decode().splitlines())}
    assert set(checksums)|{"SHA256SUMS.txt"}==set(names)
    for n,h in checksums.items():assert sha(z.read(n))==h
    assert z.read("bugclipcheck.exe")==a.source_cli.read_bytes()
    gui=z.read("BugClipCheck-GUI.exe")
    assert gui==a.source_gui.read_bytes()
    assert all(x.encode(enc) not in gui for x in ("--session-smoke","--bench") for enc in ("utf-8","utf-16le","utf-16be"))
    assert all("GUI-test" not in n for n in names)
    a.out.mkdir(parents=True,exist_ok=False)
    z.extractall(a.out)
    for n,h in checksums.items():assert sha((a.out/n).read_bytes())==h
    print(json.dumps({"zip_sha256":digest,"member_count":len(names),"cli_sha256":checksums["bugclipcheck.exe"],"gui_sha256":checksums["BugClipCheck-GUI.exe"],"exact_built_pair":True,"no_test_flags":True},indent=2))
