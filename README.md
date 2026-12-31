# BugClipCheck

**Can the engineer still read the error code after the recording fits the ticket?**

BugClipCheck prepares *local* screen recordings for handoff. Supply the ticket's exact byte cap, a timestamp and the rectangle with the important detail. It produces a playable H.264 MP4 plus a side-by-side, original-pixel crop of that moment. No upload, account, Python or service is required by the portable CLI. Bring your own trusted FFmpeg and FFprobe.

**v0.1.0 Preview · Windows x64 portable CLI · [繁體中文](README.zh-HK.md) · [Validation](docs/VALIDATION.md) · [Research and alternatives](docs/RESEARCH.md)**

![Actual offline review: source and candidate ERROR 42 at the same time and rectangle](docs/demo-review.png)

## A two-minute Windows run

1. Unzip the portable package into a new folder. Open PowerShell there. Get **trusted, up-to-date, real** FFmpeg and FFprobe binaries with H.264/libx264 and AAC support. Use your installed binaries; the ZIP intentionally does not include them.
2. With the bundled **synthetic** recording, run the following. Replace the two example helper paths with the actual absolute paths on your machine. The output folder must not already exist.

```powershell
.\bugclipcheck.exe --ffmpeg "C:\Tools\ffmpeg\bin\ffmpeg.exe" --ffprobe "C:\Tools\ffmpeg\bin\ffprobe.exe" --max-bytes 50000 --at 1 --region 16,28,178,34 --out .\review-demo -- .\example.mkv
```

3. Open `review-demo\case-001\review.html` locally and compare **ERROR 42**, including the last digit. Play the video too. Share **only** `clip.mp4` if the detail is readable and you have checked the whole recording for sensitive material. The crops themselves may be confidential.
4. For your recording, replace the last path, timestamp and rectangle. Coordinates are `X,Y,width,height` in the original frame, starting top left. Use even numbers. Seconds start at 0. To process a batch, append up to 32 local input paths after `--`. Each uses the same selection; use separate runs for unrelated layouts.

`--max-bytes 10000000` means **10,000,000 bytes**, not 10 MiB. The budget limits the MP4 only, not reports and crops. Specify the actual attachment cap for your destination.

## Why a clip passes (or does not)

- Already a recognized MP4 with 8-bit H.264/yuv420p and at most one AAC stream under the cap? Copy it byte-for-byte. Compatible streams in another supported wrapper? First try remux without re-encoding. Only encode when needed; at most three measured bitrate attempts, retaining dimensions. Refuse when a target cannot be met.
- A new probe checks codec, audio presence, dimensions and duration (within 0.25 s). Separate FFmpeg runs decode source and candidate to the end with errors treated as failures; decoded video frame counts must match. The program checks actual file length and creates paired PNGs at the chosen time. The HTML is local and script-free.
- Only completed cases are renamed into `case-###`. Any successful cases survive failures elsewhere in the batch. Exit `0` means every case passed technical checks, `1` means one or more cases failed, `2` means configuration or output setup failed. Ordinals match the input order.
- No automatic test proves a viewer can read the screen. A passing report is **not** a human approval, privacy guarantee, or proof an external service will accept the file.

## Scope

For normal, completed, self-contained screen recordings on a local disk. MP4/MOV, MKV and WebM; exactly one non-rotated, square-pixel video stream and at most one audio stream; even dimensions up to 4096×2160, maximum 600 s, 4 GB input, 90 s per media subprocess. Encodes use CPU, H.264/yuv420p, preserve frame dimensions, and convert audio to stereo AAC. Very large/slow or malformed recordings can fail. No capture, trim, subtitle preservation, multiple audio tracks, HDR mastering, OCR, visual quality scoring, GPU encoding or one-click issue-tracker integration. Output is not a sanitised copy: particularly, byte-copy mode preserves all metadata. Use a working directory only you control; never use an actively changing recording, a network-mounted folder, or a hostile media source. The checks are not a sandbox or forensic chain of custody.

Use direct trusted executable paths, not shell scripts or version-manager wrappers. No helper downloads or network URLs are accepted by the application. Console diagnostics can contain local file paths; don't publish them without reviewing. Interruption may leave a `.working-###` staging folder. It is not a verified output.

## Build and test

Requires Rust 1.78+; no third-party Rust dependencies. To run end-to-end tests you also need Python 3.9+ and trusted FFmpeg/FFprobe with libx264, AAC, FFV1 and PNG.

```sh
cargo fmt -- --check
cargo test --locked
cargo build --release --locked
python tests/e2e.py --cli target/release/bugclipcheck
```

On Windows use `target/release/bugclipcheck.exe`. Test helpers default to the FFmpeg binaries on your **trusted** development PATH; override with `--ffmpeg` and `--ffprobe`. `python tools/make_demo.py --ffmpeg /absolute/path/to/ffmpeg --out example.mkv` creates the example, without replacing an existing file.

MIT OR Apache-2.0, at your option. FFmpeg and codecs are external software, not covered by this project's license. The Windows Preview is unsigned.