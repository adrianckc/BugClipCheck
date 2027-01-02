# BugClipCheck · 1.0.0 codebase (independent experimental GUI candidate)

**Can your colleague still read the error code when the video fits the ticket?**

BugClipCheck is a local, Windows-first preflight tool for screen recording evidence. Choose an exact byte limit and the important time/rectangle anchors, verify a private candidate, compare the original/candidate crops, then explicitly export a share copy. It does not upload anything, and does not use AI to claim readability.

[繁體中文（香港）](README.zh-HK.md) · [Validation](docs/VALIDATION.md) · [Product research](docs/RESEARCH.md) · [Dependency inventory](docs/DEPENDENCIES.json)

![Native GUI with synthetic error-code detail; helper paths replaced with placeholders for the screenshot](docs/gui-preflight.png)

[Dark mode / 繁體中文 screenshot](docs/gui-preflight-dark-zh.png)

**Candidate only, not a Stable release.** This independent candidate package adds an off-by-default Fast preview (experimental) checkbox. The unchanged full decoder and source/helper SHA-256 checks remain; later preview requests can reuse only the verified timeline. Read [candidate GUI verification and limitations](docs/GUI-SESSION-EXPERIMENT.md). The previous Stable release remains unchanged.

## Windows quick start

1. Extract the Windows x64 ZIP to a new folder; launch **BugClipCheck-GUI.exe**. Windows .NET Framework 4.5+ is required for the GUI (normally present on current Windows). The separate Rust CLI does not require .NET.
2. Select your real, trusted and maintained FFmpeg and FFprobe executables, not scripts or shims. Verify helpers (this executes the chosen binaries and records SHA-256, version and required encoder availability). [Upstream download and Windows distributors](https://ffmpeg.org/download.html). No FFmpeg download/bundling by this app.
3. Choose or drop the included **synthetic** `example.mkv`, set a fresh private output folder and a cap of **50,000 bytes**. Preview at about 1 s, drag the rectangle over **ERROR 42**, add an anchor; optionally preview and mark more (up to 8). Keyboard: Tab to the region canvas, use arrow keys to move by two source pixels, Shift+arrows to resize, Home to select the full frame. Toggle Dark or 繁體中文 in the header.
4. Prepare private copies. Inspect the generated HTML review and play the entire candidate. An exact-size and full-decode pass is not human review. If any detail is unclear, increase the cap or recapture.
5. Select the candidate and affirm that you reviewed every anchor and the entire clip, including privacy. Export into a new share folder. It contains only `clip.mp4` and a minimal `receipt.json`, not the source images or private report. Share the clip manually after reviewing it. The receipt records the user's attestation, not an independent certification.

**Important:** The private working folders/crops/reports can contain personal information; do not upload the whole folder. The app never publishes. A share copy is neither redacted nor certified safe. Audio/metadata can contain private material. Default stream-compatible, under-cap MP4 is copied byte-for-byte (including its original metadata); choosing Strip ordinary tags forces remux/encode, without claiming all metadata is removed. Mute explicitly removes audio. Non-copy output attempts ordinary tags/chapter removal. Two-pass CPU is optional and can take longer.

## CLI and batch

Supply trusted absolute executable paths. On Windows PowerShell:

```powershell
.\bugclipcheck.exe doctor --ffmpeg "C:\Tools\ffmpeg\bin\ffmpeg.exe" --ffprobe "C:\Tools\ffmpeg\bin\ffprobe.exe"
.\bugclipcheck.exe --ffmpeg "C:\Tools\ffmpeg\bin\ffmpeg.exe" --ffprobe "C:\Tools\ffmpeg\bin\ffprobe.exe" --max-bytes 50000 --at 1 --region 16,28,178,34 --anchor '2.875;4,4,12,12' --out .\private-demo -- .\example.mkv
```

Review `private-demo\case-001\review.html`, then **only after personal review**:

```powershell
.\bugclipcheck.exe approve --case .\private-demo\case-001 --share-out .\shared-demo --confirm-reviewed yes
```

Options: `--ffmpeg-sha256` / `--ffprobe-sha256` pin known fingerprints; `--audio keep|mute`, `--metadata preserve|strip`, `--encode-mode fast|two-pass`, `--cancel-file <new-local-path>` (creation requests cooperative cancellation). GUI pins the verified helper fingerprints during preview and processing. `--at` seconds and `--region X,Y,W,H` use even original-pixel coordinates. Additional `--anchor 'seconds;X,Y,W,H'` flags choose up to 8 points. Append up to 32 source paths after `--`; the same anchors apply to every input, so separate unrelated layouts. Output directories must not exist. At most 3 encode attempts, actual file length ≤ cap. Caps are **file bytes** (10,000,000 bytes is decimal 10 MB); no fixed platform-limit promises and no email transport-overhead calculation. Exit 0 all succeeded, 1 item failure, 2 bad setup, 130 cancellation while preparing.

## What is actually checked

- Hash source before/after; reject wrong original dimensions or unsafe local path shapes; never modify it.
- Prefer byte-copy/remux; H.264/yuv420p with optional AAC and original frame dimensions. When encoding, apply measured byte cap, no `-fs` truncation.
- Probe the candidate, full source/candidate decoding, decoded frame counts, complete normalized presentation timestamp sequence (≤5 ms mismatch), length/duration, final file bytes. Select exact matching decoded frame index for every chosen time at or after the requested timestamp; convert the entire frame to full-range RGB24 with accurate rounding/bitexact at original dimensions before cutting the pixel rectangle. The separate test oracle decodes the entire frame and slices the RGB bytes independently. Reports include actual source/candidate timestamps and crop pixel coordinates; the selected helper's RGB conversion is not a guarantee identical across unrelated FFmpeg versions.
- On successful technical checks only, rename a staged private case into place. Share export requires explicit user attestation and rechecks candidate SHA-256 and byte cap against the private report. Its separate receipt contains no source names, paths, image/text, or fingerprints.
- The GUI's real mouse ROI mapping is tested in the Windows Forms harness; its local media review uses script-free HTML paired crops. Time-to-preview currently scans the source timeline and may be slow on large recordings.

## Safety and limitations

Windows-first, finished local MP4/MOV, MKV and WebM. Exactly one non-rotated, square-pixel SDR video stream, up to one audio stream; even dimensions up to 4096×2160, up to 600 seconds, 4 GB input, 72,000 unique increasing frame timestamps; media subprocess timeout 120 s each. HDR/wide-gamut tags, unsupported streams, malformed media, incorrect geometry, nonmatching timelines or impossible budgets fail explicitly. No trimming, multiple audio-track mixing, screen capture, OCR, general redaction, GPU codec, online upload, installer, or background watch folder.

Explicit absolute helper executables; Windows local fixed/removable drive checks, ordinary names/no reparse points, protocol/demuxer allowlists, Windows Job Object kill-on-close and active process/memory caps; cancellation while preparing or decoding preview. These measures are **not a sandbox**, do not prove FFmpeg integrity beyond the fingerprint, and do not defeat hostile local races, malicious helpers or every codec vulnerability. Use updated vetted builds and a folder only you control. See [FFmpeg security](https://ffmpeg.org/security.html) and [download verification](https://ffmpeg.org/download.html). Report/log contents are not signed forensic evidence; a local person able to edit a report and its candidate can forge them. CLI diagnostics may include paths. Unexpected interruption can leave an unverified `.working-###` folder. No network feature or telemetry. The Windows build is unsigned. Stable means the documented local workflow and tested fixture scope passed mechanical acceptance, not a signed or comprehensively security-certified production release.

## Build / test

Rust 1.88+ with pinned Cargo.lock, Python 3.11+ for tests, trusted FFmpeg/FFprobe with libx264, AAC, FFV1, PNG. GUI builds with the Windows inbox .NET Framework compiler; no external GUI framework.

```sh
cargo fetch --locked
cargo fmt -- --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
cargo build --release --locked
python tests/e2e.py --cli target/release/bugclipcheck
```

Before distributing any build, set RUSTFLAGS with --remap-path-prefix for the workspace and CARGO_HOME to avoid embedding local build paths. For Windows use `bugclipcheck.exe`. Then `powershell -File gui/build.ps1` produces `target/release/BugClipCheck-GUI.exe`. Run `python tests/stable_corpus.py --cli target/release/bugclipcheck.exe` for 24 sources × 3 caps. See `tools/benchmark.py` for reproducible synthetic measurement. The GUI smoke harness is compiled separately and not distributed.

MIT OR Apache-2.0, at your option. FFmpeg, codecs, and .NET Framework are independent external software, not covered by this repository's license. No paid APIs or bundled FFmpeg.