//! Offline verification preflight for screen recordings. No network client or shell.
use std::{
    collections::HashSet,
    env,
    ffi::{OsStr, OsString},
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};
type R<T> = Result<T, String>;
const HELP: &str = "BugClipCheck 0.1.0 Preview\nbugclipcheck --ffmpeg ABS_EXE --ffprobe ABS_EXE --max-bytes N --at SECONDS --region X,Y,W,H --out NEW_FOLDER -- INPUT [INPUT...]\nLocal MP4 / MOV / MKV / WebM; a single video and at most one audio stream. 1-32 clips. Same selection applies to batch. Coordinates in original pixels (even dimensions/coordinates). Open each case/review.html to inspect before sharing. No upload or automatic readability score.";
fn ioerr(e: io::Error) -> String {
    e.to_string()
}
macro_rules! fail {($($v:tt)*)=>{return Err(format!($($v)*))}}
#[derive(Clone, Copy)]
struct Rect {
    x: u32,
    y: u32,
    w: u32,
    h: u32,
}
impl Rect {
    fn parse(s: &str) -> R<Self> {
        let v = s
            .split(',')
            .map(str::parse::<u32>)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| "region: use X,Y,W,H")?;
        if v.len() != 4 || v.iter().any(|n| *n > 8192 || n % 2 != 0) || v[2] < 2 || v[3] < 2 {
            fail!("region: four even coordinates/dimensions required, width and height >= 2")
        }
        Ok(Self {
            x: v[0],
            y: v[1],
            w: v[2],
            h: v[3],
        })
    }
    fn fits(self, w: u32, h: u32) -> bool {
        self.x + self.w <= w && self.y + self.h <= h
    }
}
fn text(x: &OsStr) -> R<&str> {
    x.to_str()
        .ok_or_else(|| "expected a text option value".into())
}
fn local(p: &Path) -> bool {
    let s = p.to_string_lossy();
    !s.starts_with("//") && !s.starts_with(r"\\")
}
// Paths are acquired only once; do not search PATH for media executables.
fn exe(s: &OsStr, expected: &str) -> R<PathBuf> {
    let p = PathBuf::from(s);
    if !p.is_absolute() || !local(&p) || !p.is_file() {
        fail!("supply a trusted absolute local {} executable", expected)
    }
    #[cfg(windows)]
    if !p.extension().is_some_and(|x| x.eq_ignore_ascii_case("exe")) {
        fail!("expected .exe")
    }
    Ok(p)
}
struct Opt {
    ff: PathBuf,
    probe: PathBuf,
    out: PathBuf,
    budget: u64,
    at: f64,
    reg: Rect,
    inputs: Vec<PathBuf>,
}
fn opts(v: Vec<OsString>) -> R<Opt> {
    let (f, ins) = v.split_at(
        v.iter()
            .position(|n| n == "--")
            .ok_or("separate options from input files with --")?,
    );
    if f.len() % 2 != 0 || !(2..=33).contains(&ins.len()) {
        fail!("supply 1 to 32 inputs and every required option")
    }
    let mut m = std::collections::HashMap::new();
    for p in f.chunks(2) {
        let k = text(&p[0])?;
        if ![
            "--ffmpeg",
            "--ffprobe",
            "--out",
            "--max-bytes",
            "--at",
            "--region",
        ]
        .contains(&k)
            || m.insert(k, &p[1]).is_some()
        {
            fail!("unknown or repeated option: {}", k)
        }
    }
    let val = |x: &str| m.get(x).copied().ok_or_else(|| format!("missing {x}"));
    let budget: u64 = text(val("--max-bytes")?)?
        .parse()
        .map_err(|_| "invalid byte limit")?;
    if budget == 0 || budget > 4_000_000_000 {
        fail!("byte limit must be 1..4000000000")
    }
    let at: f64 = text(val("--at")?)?
        .parse()
        .map_err(|_| "invalid timestamp")?;
    if !at.is_finite() || !(0.0..=600.0).contains(&at) {
        fail!("timestamp must be 0..600 seconds")
    }
    let out = PathBuf::from(val("--out")?);
    if !local(&out) || out.file_name().is_none() {
        fail!("use a new local output directory")
    }
    Ok(Opt {
        ff: exe(val("--ffmpeg")?, "ffmpeg")?,
        probe: exe(val("--ffprobe")?, "ffprobe")?,
        out,
        budget,
        at,
        reg: Rect::parse(text(val("--region")?)?)?,
        inputs: ins[1..].iter().map(PathBuf::from).collect(),
    })
}
fn drain<T: Read>(mut t: T, max: usize) -> Vec<u8> {
    let mut out = Vec::new();
    let mut b = [0; 4096];
    loop {
        match t.read(&mut b) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                let k = n.min(max - out.len());
                out.extend_from_slice(&b[..k]);
            }
        }
    }
    out
}
fn run(p: &Path, args: Vec<OsString>) -> R<String> {
    let mut c = Command::new(p);
    c.args(args)
        .env_remove("FFREPORT")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut ch = c.spawn().map_err(ioerr)?;
    let o = ch.stdout.take().unwrap();
    let e = ch.stderr.take().unwrap();
    let t = thread::spawn(move || drain(o, 16384));
    let et = thread::spawn(move || drain(e, 4096));
    let now = Instant::now();
    let status = loop {
        if let Some(s) = ch.try_wait().map_err(ioerr)? {
            break s;
        }
        if now.elapsed() > Duration::from_secs(90) {
            let _ = ch.kill();
            let _ = ch.wait();
            fail!("media subprocess exceeded 90 seconds")
        }
        thread::sleep(Duration::from_millis(35))
    };
    let stdout = t.join().map_err(|_| "stdout read failed")?;
    let stderr = et.join().map_err(|_| "stderr read failed")?;
    if !status.success() {
        fail!(
            "media helper failed: {}",
            String::from_utf8_lossy(&stderr)
                .lines()
                .take(3)
                .collect::<Vec<_>>()
                .join(" | ")
        )
    }
    Ok(String::from_utf8_lossy(&stdout).into_owned())
}
fn args(s: &[&str]) -> Vec<OsString> {
    s.iter().map(OsString::from).collect()
}
fn patharg(p: &Path) -> OsString {
    p.as_os_str().to_owned()
}
fn inp() -> Vec<OsString> {
    args(&[
        "-nostdin",
        "-hide_banner",
        "-filter_threads",
        "2",
        "-filter_complex_threads",
        "2",
        "-v",
        "error",
        "-xerror",
        "-n",
        "-protocol_whitelist",
        "file",
        "-format_whitelist",
        "mov,matroska,webm",
        "-threads",
        "2",
        "-i",
    ])
}
#[derive(Debug)]
struct Meta {
    w: u32,
    h: u32,
    secs: f64,
    v: String,
    pix: String,
    a: Option<String>,
    fmt: String,
}
fn parse_probe(s: &str) -> R<Meta> {
    let (mut vid, mut aud, mut fmt, mut dur) = (None, None, None, None);
    let mut m = std::collections::HashMap::new();
    for l in s.lines() {
        let l = l.trim();
        if l == "[STREAM]" || l == "[FORMAT]" {
            m.clear()
        } else if l == "[/STREAM]" {
            let field = |k: &str| m.get(k).copied().ok_or_else(|| format!("missing {k}"));
            match field("codec_type")? {
                "video" => {
                    if vid.is_some()
                        || m.get("DISPOSITION:attached_pic") == Some(&"1")
                        || m.get("rotation")
                            .is_some_and(|s| s.parse::<i32>().unwrap_or(1) != 0)
                    {
                        fail!("multiple, cover art or rotated video is not supported")
                    }
                    let w: u32 = field("width")?.parse().map_err(|_| "bad width")?;
                    let h: u32 = field("height")?.parse().map_err(|_| "bad height")?;
                    if !(2..=4096).contains(&w)
                        || !(2..=2160).contains(&h)
                        || w % 2 != 0
                        || h % 2 != 0
                    {
                        fail!("requires even video dimensions up to 4096x2160")
                    }
                    let sar = m.get("sample_aspect_ratio").copied().unwrap_or("N/A");
                    if !["N/A", "1:1"].contains(&sar) {
                        fail!("non-square pixels not supported")
                    }
                    vid = Some((
                        w,
                        h,
                        field("codec_name")?.to_owned(),
                        field("pix_fmt")?.to_owned(),
                    ));
                }
                "audio" => {
                    if aud.is_some() {
                        fail!("multiple audio streams not supported")
                    }
                    aud = Some(field("codec_name")?.to_owned())
                }
                _ => fail!("unsupported subtitle/data/attachment stream"),
            }
        } else if l == "[/FORMAT]" {
            fmt = m.get("format_name").copied().map(str::to_owned);
            dur = m.get("duration").and_then(|x| x.parse::<f64>().ok())
        } else if let Some((k, v)) = l.split_once('=') {
            m.insert(k, v);
        }
    }
    let (w, h, v, pix) = vid.ok_or("no video")?;
    let secs = dur.ok_or("unknown duration")?;
    if !secs.is_finite() || secs <= 0.0 || secs > 600.0 {
        fail!("requires duration >0 and <=600 seconds")
    }
    Ok(Meta {
        w,
        h,
        v,
        pix,
        a: aud,
        secs,
        fmt: fmt.ok_or("unknown container")?,
    })
}
fn probe(o: &Opt, p: &Path) -> R<Meta> {
    let mut v=args(&["-v","error","-protocol_whitelist","file","-format_whitelist","mov,matroska,webm","-show_entries","stream=codec_type,codec_name,width,height,pix_fmt,sample_aspect_ratio:stream_disposition=attached_pic:stream_side_data=rotation:format=duration,format_name","-of","default","-i"]);
    v.push(patharg(p));
    parse_probe(&run(&o.probe, v)?)
}
fn h264(m: &Meta) -> bool {
    m.v == "h264" && m.pix == "yuv420p" && m.a.as_deref().map_or(true, |v| v == "aac")
}
fn preview(o: &Opt, from: &Path, to: &Path) -> R<()> {
    let mut a = inp();
    a.push(patharg(from));
    let r = o.reg;
    let crop = format!("crop={}:{}:{}:{}", r.w, r.h, r.x, r.y);
    a.extend(args(&[
        "-ss",
        &format!("{:.6}", o.at),
        "-map",
        "0:v:0",
        "-an",
        "-frames:v",
        "1",
        "-vf",
        &crop,
        "-c:v",
        "png",
        "-threads",
        "1",
        "-update",
        "1",
    ]));
    a.push(patharg(to));
    run(&o.ff, a)?;
    if !to.is_file() || fs::metadata(to).map_err(ioerr)?.len() < 30 {
        fail!("no review frame at requested time")
    }
    Ok(())
}
fn decoded_count(o: &Opt, p: &Path) -> R<u64> {
    let mut a = inp();
    a.push(patharg(p));
    a.extend(args(&[
        "-map",
        "0:v:0",
        "-map",
        "0:a:0?",
        "-fps_mode",
        "passthrough",
        "-progress",
        "pipe:1",
        "-stats_period",
        "1000",
        "-f",
        "null",
        "-",
    ]));
    let log = run(&o.ff, a)?;
    if !log.lines().any(|line| line.trim() == "progress=end") {
        fail!("full media decode did not finish")
    }
    log.lines()
        .filter_map(|line| {
            line.trim()
                .strip_prefix("frame=")?
                .trim()
                .parse::<u64>()
                .ok()
        })
        .rfind(|v| *v > 0)
        .ok_or_else(|| "empty decoded video".into())
}
fn bit_rate(b: u64, seconds: f64, frac: f64, has_audio: bool) -> Option<u64> {
    let total = (b as f64 * 8.0 / seconds * frac) as u64;
    let v = total.checked_sub(if has_audio { 64_000 } else { 0 })?;
    (v >= 12_000).then(|| v.min(80_000_000))
}
fn encode(o: &Opt, from: &Path, to: &Path, m: &Meta, frac: f64) -> R<()> {
    let rate = bit_rate(o.budget, m.secs, frac, m.a.is_some())
        .ok_or("budget too small at original dimensions/duration")?;
    let mut a = inp();
    a.push(patharg(from));
    a.extend(args(&[
        "-map",
        "0:v:0",
        "-map",
        "0:a:0?",
        "-map_metadata",
        "-1",
        "-map_chapters",
        "-1",
        "-c:v",
        "libx264",
        "-preset",
        "veryfast",
        "-threads",
        "2",
        "-pix_fmt",
        "yuv420p",
        "-b:v",
        &rate.to_string(),
        "-maxrate",
        &rate.to_string(),
        "-bufsize",
        &(rate * 2).to_string(),
        "-c:a",
        "aac",
        "-b:a",
        "64000",
        "-ac",
        "2",
        "-movflags",
        "+faststart",
        "-f",
        "mp4",
    ]));
    a.push(patharg(to));
    run(&o.ff, a).map(|_| ())
}
fn magic_mp4(p: &Path) -> bool {
    let mut b = [0; 12];
    fs::File::open(p)
        .and_then(|mut f| f.read_exact(&mut b))
        .is_ok()
        && &b[4..8] == b"ftyp"
        && matches!(
            &b[8..12],
            b"isom" | b"iso2" | b"mp41" | b"mp42" | b"avc1" | b"M4V "
        )
}
struct Stage {
    p: PathBuf,
    published: bool,
}
impl Drop for Stage {
    fn drop(&mut self) {
        if !self.published {
            for n in [
                "clip.mp4",
                "before.png",
                "after.png",
                "report.json",
                "review.html",
            ] {
                let _ = fs::remove_file(self.p.join(n));
            }
            let _ = fs::remove_dir(&self.p);
        }
    }
}
fn item(o: &Opt, index: usize, p: &Path) -> R<()> {
    if !local(p) || !p.is_file() {
        fail!("not a regular local file")
    }
    let src = fs::canonicalize(p).map_err(ioerr)?;
    let orig = fs::metadata(&src).map_err(ioerr)?;
    if orig.len() == 0 || orig.len() > 4_000_000_000 {
        fail!("input length out of range")
    }
    let m = probe(o, &src)?;
    if !o.reg.fits(m.w, m.h) || o.at >= m.secs {
        fail!("time or region outside video")
    }
    let stage = o.out.join(format!(".working-{index:03}"));
    fs::create_dir(&stage).map_err(ioerr)?;
    let mut guard = Stage {
        p: stage.clone(),
        published: false,
    };
    let target = stage.join("clip.mp4");
    let eligible = orig.len() <= o.budget && h264(&m);
    let same = eligible && magic_mp4(&src);
    let mut mode = "encode";
    let mut attempts = 0;
    if same {
        fs::copy(&src, &target).map_err(ioerr)?;
        mode = "byte-copy";
    } else if eligible {
        let mut a = inp();
        a.push(patharg(&src));
        a.extend(args(&[
            "-map",
            "0:v:0",
            "-map",
            "0:a:0?",
            "-map_metadata",
            "-1",
            "-map_chapters",
            "-1",
            "-c",
            "copy",
            "-movflags",
            "+faststart",
            "-f",
            "mp4",
        ]));
        a.push(patharg(&target));
        run(&o.ff, a)?;
        if fs::metadata(&target).map_err(ioerr)?.len() <= o.budget {
            mode = "remux"
        } else {
            fs::remove_file(&target).map_err(ioerr)?;
        }
    }
    if mode == "encode" {
        let mut ok = false;
        for factor in [0.86, 0.66, 0.45] {
            attempts += 1;
            encode(o, &src, &target, &m, factor)?;
            if fs::metadata(&target).map_err(ioerr)?.len() <= o.budget {
                ok = true;
                break;
            }
            fs::remove_file(&target).map_err(ioerr)?;
        }
        if !ok {
            fail!("byte target not met after 3 attempts")
        }
    }
    let bytes = fs::metadata(&target).map_err(ioerr)?.len();
    let v = probe(o, &target)?;
    if bytes == 0
        || bytes > o.budget
        || !magic_mp4(&target)
        || !h264(&v)
        || !v.fmt.split(',').any(|s| s == "mp4")
        || v.w != m.w
        || v.h != m.h
        || v.a.is_some() != m.a.is_some()
        || (m.secs - v.secs).abs() > 0.25
    {
        fail!("output failed stream, format, size or duration checks")
    }
    let source_frames = decoded_count(o, &src)?;
    let output_frames = decoded_count(o, &target)?;
    if source_frames != output_frames {
        fail!("decoded frame count differs: {source_frames} vs {output_frames}")
    }
    preview(o, &src, &stage.join("before.png"))?;
    preview(o, &target, &stage.join("after.png"))?;
    let final_meta = fs::metadata(&src).map_err(ioerr)?;
    if final_meta.len() != orig.len() || orig.modified().ok() != final_meta.modified().ok() {
        fail!("source changed during processing")
    }
    let r = o.reg;
    fs::write(stage.join("report.json"),format!("{{\"schema\":1,\"technical_checks\":\"passed\",\"readability\":\"human_review_required\",\"mode\":\"{mode}\",\"attempts\":{attempts},\"source_bytes\":{},\"output_bytes\":{bytes},\"max_bytes\":{},\"timestamp_seconds\":{},\"region\":[{},{},{},{}],\"duration_seconds\":{},\"width\":{},\"height\":{},\"video_codec\":\"h264\",\"source_decoded_frames\":{source_frames},\"output_decoded_frames\":{output_frames},\"full_output_decode\":true}}\n",orig.len(),o.budget,o.at,r.x,r.y,r.w,r.h,v.secs,v.w,v.h)).map_err(ioerr)?;
    fs::write(
        stage.join("review.html"),
        format!(
            include_str!("review.html"),
            index = index,
            mode = mode,
            bytes = bytes,
            limit = o.budget,
            t = o.at,
            x = r.x,
            y = r.y,
            w = r.w,
            h = r.h
        ),
    )
    .map_err(ioerr)?;
    fs::rename(&stage, o.out.join(format!("case-{index:03}"))).map_err(ioerr)?;
    guard.published = true;
    Ok(())
}
fn main_run() -> R<i32> {
    let vs = env::args_os().skip(1).collect::<Vec<_>>();
    if vs.is_empty() || vs.iter().any(|s| s == "--help" || s == "-h") {
        println!("{HELP}");
        return Ok(0);
    }
    if vs.len() == 1 && vs[0] == "--version" {
        println!("BugClipCheck 0.1.0 Preview");
        return Ok(0);
    }
    let mut o = opts(vs)?;
    if !o
        .out
        .parent()
        .map_or(true, |p| p.as_os_str().is_empty() || p.is_dir())
    {
        fail!("output parent must exist")
    }
    fs::create_dir(&o.out).map_err(|e| format!("output directory must be new: {e}"))?;
    o.out = fs::canonicalize(&o.out).map_err(ioerr)?;
    let mut bad = 0;
    let mut seen = HashSet::new();
    for (i, p) in o.inputs.iter().enumerate() {
        let idx = i + 1;
        let result = if !local(p) {
            Err("remote paths not accepted".into())
        } else if fs::canonicalize(p).ok().is_some_and(|p| !seen.insert(p)) {
            Err("duplicate input".into())
        } else {
            item(&o, idx, p)
        };
        match result {
            Ok(()) => println!("case-{idx:03}: verified file; open review.html before sharing"),
            Err(e) => {
                eprintln!("case-{idx:03}: FAILED: {e}");
                bad += 1
            }
        }
    }
    Ok(if bad == 0 { 0 } else { 1 })
}
fn main() {
    match main_run() {
        Ok(s) => std::process::exit(s),
        Err(e) => {
            eprintln!("error: {e}\n{HELP}");
            std::process::exit(2)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rectangle() {
        assert!(Rect::parse("2,0,10,12").unwrap().fits(12, 12));
        assert!(!Rect::parse("2,0,10,12").unwrap().fits(11, 12));
        for s in ["0,0,0,2", "0,1,4,4", "0,x,1,2", "0,2,2", "10000,8,8,8"] {
            assert!(Rect::parse(s).is_err())
        }
    }
    #[test]
    fn budget() {
        assert!(bit_rate(100, 4., 0.86, true).is_none());
        assert_eq!(bit_rate(1_000_000, 8., 0.8, true), Some(736_000));
    }
    #[test]
    fn ambiguous() {
        assert!(parse_probe("[STREAM]\ncodec_type=subtitle\n[/STREAM]").is_err());
        assert!(parse_probe("[FORMAT]\nduration=NaN\n[/FORMAT]").is_err());
    }
    #[test]
    fn not_network() {
        assert!(!local(Path::new("//server/f")));
        assert!(!local(Path::new(r"\\share\x")));
    }
}
