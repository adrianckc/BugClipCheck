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
mod safety;
use serde_json::{json, Value};
use std::sync::OnceLock;
static CANCEL: OnceLock<PathBuf> = OnceLock::new();
fn cancelled() -> bool {
    CANCEL.get().is_some_and(|p| p.is_file())
}
type R<T> = Result<T, String>;
const HELP: &str = "BugClipCheck\nPrepare: bugclipcheck --ffmpeg ABS --ffprobe ABS --max-bytes N --at SEC --region X,Y,W,H --out NEW_FOLDER [--anchor SEC;X,Y,W,H] [--audio keep|mute] [--metadata preserve|strip] [--encode-mode fast|two-pass] [--cancel-file LOCAL] -- INPUT...\nDoctor: bugclipcheck doctor --ffmpeg ABS --ffprobe ABS\nFrame: bugclipcheck frame --ffmpeg ABS --ffprobe ABS --input FILE --at SEC --image NEW.PNG\nExperimental Windows session: frame-session (see docs/SESSION-EXPERIMENT.md)\nApprove: bugclipcheck approve --case CASE_FOLDER --share-out NEW_FOLDER --confirm-reviewed yes\nTechnical pass is not a readable/privacy approval.";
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
    if !p.is_absolute() || !local(&p) {
        fail!("supply a trusted absolute local {} executable", expected)
    }
    #[cfg(windows)]
    if !p.extension().is_some_and(|x| x.eq_ignore_ascii_case("exe")) {
        fail!("expected .exe")
    }
    safety::local_existing(&p, false)
}
#[derive(Clone, Copy)]
struct Anchor {
    at: f64,
    reg: Rect,
}
struct Opt {
    ff: PathBuf,
    probe: PathBuf,
    out: PathBuf,
    budget: u64,
    at: f64,
    reg: Rect,
    inputs: Vec<PathBuf>,
    anchors: Vec<Anchor>,
    mute: bool,
    strip: bool,
    two_pass: bool,
}
fn opts(v: Vec<OsString>) -> R<Opt> {
    let (f, ins) = v.split_at(
        v.iter()
            .position(|n| n == "--")
            .ok_or("separate options from input files with --")?,
    );
    if !f.len().is_multiple_of(2) || !(2..=33).contains(&ins.len()) {
        fail!("supply 1 to 32 inputs and every required option")
    }
    let mut m = std::collections::HashMap::new();
    let mut anchors = Vec::new();
    for p in f.chunks(2) {
        let k = text(&p[0])?;
        if k == "--anchor" {
            let (t, r) = text(&p[1])?.split_once(';').ok_or("anchor: SEC;X,Y,W,H")?;
            let at: f64 = t.parse().map_err(|_| "invalid anchor timestamp")?;
            if !at.is_finite() || !(0.0..=600.0).contains(&at) || anchors.len() >= 7 {
                fail!("invalid anchor/count (8 maximum including primary)")
            };
            anchors.push(Anchor {
                at,
                reg: Rect::parse(r)?,
            });
            continue;
        }

        if ![
            "--ffmpeg",
            "--ffprobe",
            "--out",
            "--max-bytes",
            "--at",
            "--region",
            "--audio",
            "--metadata",
            "--encode-mode",
            "--cancel-file",
            "--ffmpeg-sha256",
            "--ffprobe-sha256",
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
    let mode = |k: &str, default: &str, other: &str| -> R<bool> {
        match m.get(k) {
            None => Ok(false),
            Some(v) if text(v)? == default => Ok(false),
            Some(v) if text(v)? == other => Ok(true),
            _ => Err(format!("invalid {k}")),
        }
    };
    if let Some(path) = m.get("--cancel-file") {
        let p = safety::vacant(Path::new(path))?;
        let _ = CANCEL.set(p);
    }
    let primary = Rect::parse(text(val("--region")?)?)?;
    anchors.insert(0, Anchor { at, reg: primary });
    for (k, h) in [
        ("--ffmpeg", "--ffmpeg-sha256"),
        ("--ffprobe", "--ffprobe-sha256"),
    ] {
        if let Some(want) = m.get(h) {
            if safety::sha(&exe(val(k)?, k)?)? != text(want)? {
                fail!("trusted helper hash no longer matches")
            }
        }
    }
    Ok(Opt {
        ff: exe(val("--ffmpeg")?, "ffmpeg")?,
        probe: exe(val("--ffprobe")?, "ffprobe")?,
        out,
        budget,
        at,
        reg: primary,
        inputs: ins[1..].iter().map(PathBuf::from).collect(),
        anchors,
        mute: mode("--audio", "keep", "mute")?,
        strip: mode("--metadata", "preserve", "strip")?,
        two_pass: mode("--encode-mode", "fast", "two-pass")?,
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
    run_full(p, args, 16384).map(|x| x.0)
}
fn run_full(p: &Path, args: Vec<OsString>, cap: usize) -> R<(String, String)> {
    if cancelled() {
        fail!("cancelled")
    }
    let mut c = Command::new(p);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x08000000);
    }
    c.current_dir(p.parent().ok_or("helper path")?);

    c.args(args)
        .env_remove("FFREPORT")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut ch = c.spawn().map_err(ioerr)?;
    let job = match safety::Job::attach(&ch) {
        Ok(j) => j,
        Err(e) => {
            let _ = ch.kill();
            let _ = ch.wait();
            return Err(e);
        }
    };

    let o = ch.stdout.take().unwrap();
    let e = ch.stderr.take().unwrap();
    let t = thread::spawn(move || drain(o, cap + 1));
    let et = thread::spawn(move || drain(e, 4096));
    let now = Instant::now();
    let status = loop {
        if let Some(s) = ch.try_wait().map_err(ioerr)? {
            break s;
        }
        if cancelled() || now.elapsed() > Duration::from_secs(120) {
            let _ = ch.kill();
            let _ = ch.wait();
            fail!("cancelled or media subprocess exceeded 120 seconds")
        }
        thread::sleep(Duration::from_millis(35))
    };
    drop(job);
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
    if stdout.len() > cap {
        fail!("media helper output exceeded bound")
    }
    Ok((
        String::from_utf8_lossy(&stdout).into_owned(),
        String::from_utf8_lossy(&stderr).into_owned(),
    ))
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
        "-max_alloc",
        "268435456",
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
                        || !w.is_multiple_of(2)
                        || !h.is_multiple_of(2)
                    {
                        fail!("requires even video dimensions up to 4096x2160")
                    }
                    if matches!(
                        m.get("color_transfer").copied(),
                        Some("smpte2084" | "arib-std-b67")
                    ) || matches!(m.get("color_primaries").copied(), Some("bt2020"))
                    {
                        fail!("HDR/wide-gamut not supported; use SDR source")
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
    let mut v=args(&["-v","error","-threads","2","-max_alloc","268435456","-protocol_whitelist","file","-format_whitelist","mov,matroska,webm","-show_entries","stream=codec_type,codec_name,width,height,pix_fmt,sample_aspect_ratio,color_transfer,color_primaries:stream_disposition=attached_pic:stream_side_data=rotation:format=duration,format_name","-of","default","-i"]);
    v.push(patharg(p));
    parse_probe(&run(&o.probe, v)?)
}
fn h264(m: &Meta) -> bool {
    m.v == "h264" && m.pix == "yuv420p" && m.a.as_deref().is_none_or(|v| v == "aac")
}
fn timeline(o: &Opt, p: &Path) -> R<Vec<f64>> {
    let mut a = args(&[
        "-v",
        "error",
        "-protocol_whitelist",
        "file",
        "-format_whitelist",
        "mov,matroska,webm",
        "-threads",
        "2",
        "-max_alloc",
        "268435456",
        "-select_streams",
        "v:0",
        "-show_entries",
        "frame=best_effort_timestamp_time",
        "-of",
        "csv=p=0",
        "-i",
    ]);
    a.push(patharg(p));
    let raw = run_full(&o.probe, a, 4_000_000)?.0;
    let mut ts = Vec::new();
    for line in raw.lines().filter(|x| !x.trim().is_empty()) {
        let value = line.split(',').next().unwrap_or("").trim();
        let t: f64 = value
            .parse()
            .map_err(|_| "missing decoded frame timestamp")?;
        if !t.is_finite() || ts.last().is_some_and(|v| *v >= t) || ts.len() >= 72_000 {
            fail!("invalid, repeated or excessive frame timestamps")
        }
        ts.push(t);
    }
    if ts.is_empty() {
        fail!("empty timestamp timeline")
    }
    let base = ts[0];
    for t in &mut ts {
        *t -= base;
    }
    Ok(ts)
}
fn frame_index(ts: &[f64], at: f64) -> R<usize> {
    ts.iter()
        .position(|t| *t + 0.000001 >= at)
        .ok_or_else(|| "no frame at or after selected time".into())
}
fn frame_png(o: &Opt, from: &Path, to: &Path, r: Rect, n: usize) -> R<()> {
    let mut a = inp();
    a.push(patharg(from));
    // Define review pixels as the original decoded frame converted to 8-bit packed
    // RGB at original dimensions, then cropped. Cropping YUV/gray before RGB
    // conversion changes chroma interpolation at edges and may select different
    // width-dependent rounding/range paths in different FFmpeg builds.
    let vf = format!(
        "select=eq(n\\,{n}),scale=iw:ih:flags=accurate_rnd+bitexact:out_range=full,format=rgb24,crop={}:{}:{}:{}",
        r.w, r.h, r.x, r.y
    );
    a.extend(args(&[
        "-map",
        "0:v:0",
        "-an",
        "-frames:v",
        "1",
        "-vf",
        &vf,
        "-fps_mode",
        "passthrough",
        "-c:v",
        "png",
        "-pix_fmt",
        "rgb24",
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
    let rate = bit_rate(o.budget, m.secs, frac, m.a.is_some() && !o.mute)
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
        "-map_metadata:s",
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
        "-fps_mode",
        "passthrough",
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
    if o.mute {
        a.extend(args(&["-an"]));
    }
    if o.two_pass {
        let log = to.with_file_name("encode-stats");
        let mut first = a.clone();
        first.extend(args(&["-pass", "1", "-passlogfile"]));
        first.push(patharg(&log));
        first.extend(args(&["-an", "-f", "null", "-"]));
        run(&o.ff, first)?;
        a.extend(args(&["-pass", "2", "-passlogfile"]));
        a.push(patharg(&log));
    }
    a.push(patharg(to));
    let result = run(&o.ff, a).map(|_| ());
    for n in [
        "encode-stats-0.log",
        "encode-stats-0.log.mbtree",
        "encode-stats-0.log.temp",
    ] {
        let _ = fs::remove_file(to.with_file_name(n));
    }
    result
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
            if let Ok(entries) = fs::read_dir(&self.p) {
                for entry in entries.flatten() {
                    if entry.file_type().is_ok_and(|x| x.is_file()) {
                        let _ = fs::remove_file(entry.path());
                    }
                }
            }
            let _ = fs::remove_dir(&self.p);
        }
    }
}
fn item(o: &Opt, index: usize, p: &Path) -> R<()> {
    let src = safety::local_existing(p, false)?;
    let orig = fs::metadata(&src).map_err(ioerr)?;
    if orig.len() == 0 || orig.len() > 4_000_000_000 {
        fail!("input length out of range")
    }
    let source_hash = safety::sha(&src)?;
    let m = probe(o, &src)?;
    if o.anchors
        .iter()
        .any(|a| !a.reg.fits(m.w, m.h) || a.at >= m.secs)
    {
        fail!("time or region outside video")
    }
    let stage = o.out.join(format!(".working-{index:03}"));
    fs::create_dir(&stage).map_err(ioerr)?;
    let mut guard = Stage {
        p: stage.clone(),
        published: false,
    };
    let target = stage.join("clip.mp4");
    let eligible =
        orig.len() <= o.budget && m.v == "h264" && m.pix == "yuv420p" && (o.mute || h264(&m));
    let same = eligible && magic_mp4(&src) && !o.mute && !o.strip;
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
            "-map_metadata:s",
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
        if o.mute {
            a.extend(args(&["-an"]));
        }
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
        || v.a.is_some() != (m.a.is_some() && !o.mute)
        || (m.secs - v.secs).abs() > 0.25
    {
        fail!("output failed stream, format, size or duration checks")
    }
    let source_frames = decoded_count(o, &src)?;
    let output_frames = decoded_count(o, &target)?;
    if source_frames != output_frames {
        fail!("decoded frame count differs: {source_frames} vs {output_frames}")
    }
    let src_ts = timeline(o, &src)?;
    let dst_ts = timeline(o, &target)?;
    if src_ts.len() as u64 != source_frames
        || dst_ts.len() as u64 != output_frames
        || src_ts
            .iter()
            .zip(&dst_ts)
            .any(|(a, b)| (a - b).abs() > 0.005)
    {
        fail!("presentation timeline changed by more than 5ms")
    }
    let mut evidence = Vec::new();
    let mut cards = String::new();
    for (i, a) in o.anchors.iter().enumerate() {
        let index = frame_index(&src_ts, a.at)?;
        let before = if i == 0 {
            "before.png".into()
        } else {
            format!("before-{:02}.png", i + 1)
        };
        let after = if i == 0 {
            "after.png".into()
        } else {
            format!("after-{:02}.png", i + 1)
        };
        frame_png(o, &src, &stage.join(&before), a.reg, index)?;
        frame_png(o, &target, &stage.join(&after), a.reg, index)?;
        evidence.push(json!({"requested_seconds":a.at,"frame_index":index,"source_pts_seconds":src_ts[index],"candidate_pts_seconds":dst_ts[index],"region":[a.reg.x,a.reg.y,a.reg.w,a.reg.h],"before":before,"after":after,"review":"human_required"}));
        cards.push_str(&format!("<h2>Anchor {} · source {:.6}s / candidate {:.6}s · frame {}</h2><section><figure><figcaption>Before · source</figcaption><img src='{}'></figure><figure><figcaption>After · candidate</figcaption><img src='{}'></figure></section>",i+1,src_ts[index],dst_ts[index],index,before,after));
    }
    let final_meta = fs::metadata(&src).map_err(ioerr)?;
    if final_meta.len() != orig.len()
        || orig.modified().ok() != final_meta.modified().ok()
        || source_hash != safety::sha(&src)?
    {
        fail!("source changed during processing")
    }
    let r = o.reg;
    let report = json!({"schema":2,"technical_checks":"passed","readability":"human_review_required","mode":mode,"attempts":attempts,"source_bytes":orig.len(),"output_bytes":bytes,"max_bytes":o.budget,"timestamp_seconds":o.at,"region":[r.x,r.y,r.w,r.h],"duration_seconds":v.secs,"width":v.w,"height":v.h,"video_codec":"h264","source_decoded_frames":source_frames,"output_decoded_frames":output_frames,"full_output_decode":true,"source_sha256":source_hash,"candidate_sha256":safety::sha(&target)?,"anchors":evidence,"audio":if o.mute{"muted"}else{"original-presence"},"metadata":if mode=="byte-copy"{"preserved"}else{"ordinary-tags-removed; not a sanitizer"},"review_state":"PRIVATE_CANDIDATE"});
    fs::write(
        stage.join("report.json"),
        serde_json::to_vec_pretty(&report).map_err(|e| e.to_string())?,
    )
    .map_err(ioerr)?;
    fs::write(
        stage.join("review.html"),
        format!(
            include_str!("review.html"),
            cards = cards,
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
fn flags(v: &[OsString]) -> R<std::collections::HashMap<String, OsString>> {
    let mut m = std::collections::HashMap::new();
    if !v.len().is_multiple_of(2) {
        fail!("expected option/value pairs")
    }
    for p in v.chunks(2) {
        if m.insert(text(&p[0])?.to_owned(), p[1].clone()).is_some() {
            fail!("duplicate option")
        }
    }
    Ok(m)
}

// Experimental Windows-only protocol: bounded JSON [timestamp, new-image-path] on
// stdin, one line per preview. No persistent timeline, source contents or images.
#[cfg(windows)]
fn frame_session(
    m: &std::collections::HashMap<String, OsString>,
    ff: PathBuf,
    probe_path: PathBuf,
) -> R<i32> {
    use std::io::{BufRead, Write};

    let val = |k: &str| {
        m.get(k)
            .map(|x| x.as_os_str())
            .ok_or_else(|| format!("missing {k}"))
    };
    let allowed = [
        "--ffmpeg",
        "--ffprobe",
        "--ffmpeg-sha256",
        "--ffprobe-sha256",
        "--input",
        "--cancel-file",
    ];
    if m.len() != allowed.len() || m.keys().any(|x| !allowed.contains(&x.as_str())) {
        fail!("unexpected or missing session option")
    }
    let _ = CANCEL.set(safety::vacant(Path::new(val("--cancel-file")?))?);
    let input = safety::local_existing(Path::new(val("--input")?), false)?;
    let mut o = Opt {
        ff,
        probe: probe_path,
        out: PathBuf::new(),
        budget: 0,
        reg: Rect {
            x: 0,
            y: 0,
            w: 2,
            h: 2,
        },
        at: 0.0,
        inputs: vec![],
        anchors: vec![],
        mute: false,
        strip: false,
        two_pass: false,
    };
    let mut cached: Option<(safety::SourceStamp, String, Meta, Vec<f64>)> = None;
    let mut stdin = io::stdin().lock();
    loop {
        let mut raw = Vec::new();
        let n = stdin
            .by_ref()
            .take(32769)
            .read_until(b'\n', &mut raw)
            .map_err(ioerr)?;
        if n == 0 {
            return Ok(0);
        }
        if n > 32768 || raw.last() != Some(&b'\n') {
            fail!("bounded newline-terminated session request required")
        }
        let req: Value =
            serde_json::from_slice(&raw).map_err(|_| "invalid preview session JSON")?;
        let pair = req
            .as_array()
            .filter(|a| a.len() == 2)
            .ok_or("expected [timestamp, image path]")?;
        let at = pair[0].as_f64().ok_or("bad timestamp")?;
        let out = safety::vacant(Path::new(pair[1].as_str().ok_or("expected image path")?))?;
        if !out
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case("png"))
        {
            fail!("image must be PNG")
        }
        if !at.is_finite() || at < 0.0 {
            fail!("timestamp outside clip")
        }
        // Preserve all fingerprints. Hash the already locked source concurrently
        // with helper fingerprint checks (one bounded worker, no media execution
        // until both checks finish). Hold the source guard only during requests.
        let mut source = safety::SourceGuard::open(&input)?;
        let digest = thread::scope(|s| -> R<String> {
            let source_hash = s.spawn(|| source.digest());
            let helpers = (|| -> R<()> {
                for (p, key) in [(&o.ff, "--ffmpeg-sha256"), (&o.probe, "--ffprobe-sha256")] {
                    safety::local_existing(p, false)?;
                    if safety::sha(p)? != text(val(key)?)? {
                        fail!("helper fingerprint changed")
                    }
                }
                Ok(())
            })();
            let h = source_hash
                .join()
                .map_err(|_| "source hash worker failed")?;
            helpers?;
            h
        })?;
        source.verify(&input)?;
        if let Some((stamp, want, _, _)) = &cached {
            if stamp != source.stamp() || *want != digest {
                fail!("source changed since initial timeline; begin a fresh session")
            }
        } else {
            let meta = probe(&o, &input)?;
            if at >= meta.secs {
                fail!("timestamp outside clip")
            }
            let ts = timeline(&o, &input)?;
            source.verify(&input)?;
            cached = Some((source.stamp().clone(), digest, meta, ts));
        }
        let (_, _, meta, ts) = cached.as_ref().ok_or("no timeline")?;
        if at >= meta.secs {
            fail!("timestamp outside clip")
        }
        let n = frame_index(ts, at)?;
        o.out = out.clone();
        o.at = at;
        let result = frame_png(
            &o,
            &input,
            &out,
            Rect {
                x: 0,
                y: 0,
                w: meta.w,
                h: meta.h,
            },
            n,
        )
        .and_then(|_| source.verify(&input));
        if let Err(e) = result {
            let _ = fs::remove_file(&out);
            return Err(e);
        }
        println!(
            "{}",
            json!({"width":meta.w,"height":meta.h,"duration":meta.secs,"timestamp":ts[n],"frame":n})
        );
        io::stdout().flush().map_err(ioerr)?;
    }
}
fn subcmd(v: &[OsString]) -> R<i32> {
    let m = flags(&v[1..])?;
    let val = |k: &str| {
        m.get(k)
            .map(|v| v.as_os_str())
            .ok_or_else(|| format!("missing {k}"))
    };
    let name = text(&v[0])?;
    if name == "approve" {
        if m.len() != 3 || text(val("--confirm-reviewed")?)? != "yes" {
            fail!("explicit human review required")
        }
        let case = safety::local_existing(Path::new(val("--case")?), true)?;
        let src = safety::local_existing(&case.join("clip.mp4"), false)?;
        let report_path = safety::local_existing(&case.join("report.json"), false)?;
        if fs::metadata(&report_path).map_err(ioerr)?.len() > 65536 {
            fail!("report too large")
        }
        let report: Value = serde_json::from_slice(&fs::read(report_path).map_err(ioerr)?)
            .map_err(|_| "malformed report")?;
        let budget = report["max_bytes"].as_u64().ok_or("missing cap")?;
        let bytes = fs::metadata(&src).map_err(ioerr)?.len();
        let expected = report["candidate_sha256"].as_str().ok_or("missing hash")?;
        if report["schema"] != 2
            || report["technical_checks"] != "passed"
            || report["review_state"] != "PRIVATE_CANDIDATE"
            || report["output_bytes"].as_u64() != Some(bytes)
            || bytes == 0
            || bytes > budget
            || safety::sha(&src)? != expected
        {
            fail!("candidate no longer matches verified report")
        }
        let share = safety::vacant(Path::new(val("--share-out")?))?;
        fs::create_dir(&share).map_err(ioerr)?;
        let mut guard = Stage {
            p: share.clone(),
            published: false,
        };
        let temp = share.join(".candidate.tmp");
        fs::copy(&src, &temp).map_err(ioerr)?;
        if safety::sha(&temp)? != expected {
            fail!("candidate copy mismatch")
        }
        fs::rename(&temp, share.join("clip.mp4")).map_err(ioerr)?;
        let receipt = json!({"schema":1,"technical_checks":"passed","human_review":"user_confirmed","output_bytes":bytes,"max_bytes":budget,"anchor_count":report["anchors"].as_array().map_or(0,Vec::len),"privacy":"manual-review-attested-not-certified"});
        fs::write(
            share.join("receipt.json"),
            serde_json::to_vec_pretty(&receipt).map_err(|e| e.to_string())?,
        )
        .map_err(ioerr)?;
        guard.published = true;
        println!("User-reviewed share copy saved; no upload");
        return Ok(0);
    }
    let ff = exe(val("--ffmpeg")?, "ffmpeg")?;
    let probe_path = exe(val("--ffprobe")?, "ffprobe")?;
    if name == "doctor" {
        if m.len() != 2 {
            fail!("unexpected option")
        }
        let ver = run(&ff, args(&["-version"]))?;
        let pver = run(&probe_path, args(&["-version"]))?;
        let caps = run_full(&ff, args(&["-hide_banner", "-encoders"]), 262144)?.0;
        let good = ver.starts_with("ffmpeg version")
            && pver.starts_with("ffprobe version")
            && caps
                .lines()
                .any(|x| x.split_whitespace().nth(1) == Some("libx264"))
            && caps
                .lines()
                .any(|x| x.split_whitespace().nth(1) == Some("aac"))
            && caps
                .lines()
                .any(|x| x.split_whitespace().nth(1) == Some("png"));
        let j = json!({"supported":good,"ffmpeg":ver.lines().next(),"ffprobe":pver.lines().next(),"ffmpeg_sha256":safety::sha(&ff)?,"ffprobe_sha256":safety::sha(&probe_path)?,"trust":"selected binary fingerprint; not a signature or security certification"});
        println!("{j}");
        return Ok(if good { 0 } else { 1 });
    }
    if name == "frame-session" {
        #[cfg(windows)]
        {
            return frame_session(&m, ff, probe_path);
        }
        #[cfg(not(windows))]
        {
            fail!("experimental preview session currently requires verified Windows file identity")
        }
    }
    if name == "frame" {
        if m.keys().any(|k| {
            ![
                "--ffmpeg",
                "--ffprobe",
                "--input",
                "--at",
                "--image",
                "--ffmpeg-sha256",
                "--ffprobe-sha256",
                "--cancel-file",
            ]
            .contains(&k.as_str())
        }) {
            fail!("unexpected option")
        }
        if let Some(path) = m.get("--cancel-file") {
            let _ = CANCEL.set(safety::vacant(Path::new(path))?);
        }
        for (p, key) in [(&ff, "--ffmpeg-sha256"), (&probe_path, "--ffprobe-sha256")] {
            if let Some(want) = m.get(key) {
                if safety::sha(p)? != text(want)? {
                    fail!("helper fingerprint changed")
                }
            }
        }
        let input = safety::local_existing(Path::new(val("--input")?), false)?;
        let out = safety::vacant(Path::new(val("--image")?))?;
        if !out
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case("png"))
        {
            fail!("image must be PNG")
        }
        let at: f64 = text(val("--at")?)?.parse().map_err(|_| "bad timestamp")?;
        let o = Opt {
            ff,
            probe: probe_path,
            out: out.clone(),
            budget: 0,
            reg: Rect {
                x: 0,
                y: 0,
                w: 2,
                h: 2,
            },
            at,
            inputs: vec![],
            anchors: vec![],
            mute: false,
            strip: false,
            two_pass: false,
        };
        let input_len = fs::metadata(&input).map_err(ioerr)?.len();
        if input_len == 0 || input_len > 4_000_000_000 {
            fail!("input length out of range")
        }
        let meta = probe(&o, &input)?;
        if !at.is_finite() || at < 0.0 || at >= meta.secs {
            fail!("timestamp outside clip")
        }
        let ts = timeline(&o, &input)?;
        let n = frame_index(&ts, at)?;
        let frame_result = frame_png(
            &o,
            &input,
            &out,
            Rect {
                x: 0,
                y: 0,
                w: meta.w,
                h: meta.h,
            },
            n,
        );
        if let Err(e) = frame_result {
            let _ = fs::remove_file(&out);
            return Err(e);
        }
        println!(
            "{}",
            json!({"width":meta.w,"height":meta.h,"duration":meta.secs,"timestamp":ts[n],"frame":n})
        );
        return Ok(0);
    }
    fail!("unknown subcommand")
}
fn main_run() -> R<i32> {
    let vs = env::args_os().skip(1).collect::<Vec<_>>();
    if vs.is_empty() || vs.iter().any(|s| s == "--help" || s == "-h") {
        println!("{HELP}");
        return Ok(0);
    }
    if vs.len() == 1 && vs[0] == "--version" {
        println!("BugClipCheck {}", env!("CARGO_PKG_VERSION"));
        return Ok(0);
    }
    if matches!(
        vs.first().and_then(|x| x.to_str()),
        Some("doctor" | "approve" | "frame" | "frame-session")
    ) {
        return subcmd(&vs);
    }
    let mut o = opts(vs)?;
    o.out = safety::vacant(&o.out)?;
    fs::create_dir(&o.out).map_err(|e| format!("output directory must be new: {e}"))?;
    let mut bad = 0;
    let mut seen = HashSet::new();
    for (i, p) in o.inputs.iter().enumerate() {
        if cancelled() {
            break;
        }
        let idx = i + 1;
        println!("case-{idx:03}: processing");
        let result = if safety::local_existing(p, false).is_err() {
            Err("remote paths not accepted".into())
        } else if fs::canonicalize(p).ok().is_some_and(|p| !seen.insert(p)) {
            Err("duplicate input".into())
        } else {
            item(&o, idx, p)
        };
        match result {
            Ok(()) => {
                println!("case-{idx:03}: PRIVATE candidate; open review.html then explicit approve")
            }
            Err(e) => {
                eprintln!("case-{idx:03}: FAILED: {e}");
                bad += 1
            }
        }
    }
    Ok(if cancelled() {
        130
    } else if bad == 0 {
        0
    } else {
        1
    })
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
