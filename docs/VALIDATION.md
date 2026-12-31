# BugClipCheck 1.0.0 Stable · mechanical acceptance · 2026-12-31 HKT

**Scope:** a local, Windows-first synthetic evidence preflight; not security certification, code signing, or a human readability study. Stable denotes the documented supported workflow after the mechanical gates below. Use independently verified trusted FFmpeg/FFprobe. No external QA pilot, signed installer, real recordings, paid API or upload was used.

## Verified baseline and Windows candidate

- The published v1.0.0-rc.1 portable archive was independently read back, SHA-256 `77f66989c9222502b31e689650c54e814bc42e60d7e27944696ab346900f5e0c`, all 13 archive members and CRC checked, freshly extracted, **21/21** original media tests passed using that exact downloaded CLI. No rebuild substituted for the published baseline.
- Candidate Windows x64 CPU tests used Rust 1.101.0 MSVC, Python 3.14.0, FFmpeg and FFprobe 8.1.2. Locked offline build, format/lint and 4 unit tests, 22 media E2E and extended corpus passed. The candidate uses a pinned Rust dependency graph and remapped build paths.
- Existing E2E covers exact byte-copy and independent source/candidate/crop SHA, remux, full decode, final marker, damaged payload, impossible budget, invalid region/time, no overwrites, duplicate and mixed batch, VFR, actual PTS, helper version/capability/fingerprint, wrong executable role and missing helper refusal, no forced overwrite, cancellation and staging cleanup, two-pass, mute and ordinary metadata stripping. Human review is never an automatic pass.
- Native Windows Forms app-only smoke exercised an initialized window with actual control mouse and keyboard event dispatch (2-source-pixel move, Shift resize), selectable canvas, a 125% then 80% control scale roundtrip with source-pixel ROI mapping, English/light and zh-HK/dark, source preview, private candidate, disabled export until human checkbox, and an explicitly synthetic **test-only** attestation. It created a verified share copy. Production GUI is built without the smoke definition; separate test executable is not distributed.
- [English screenshot](gui-preflight.png) · [繁體中文 / dark screenshot](gui-preflight-dark-zh.png). These are actual native GUI renders on synthetic media with neutral path placeholders; no private paths. App manifest enables system-DPI awareness; the test simulated enlarged control geometry without changing host DPI. It does **not** establish accessibility certification, actual physical monitor/per-monitor-DPI transitions or a human usability study.

## Stable corpus: 24 generated sources × 3 feasible byte caps

**72/72** technical cases passed, 2,970 decoded frames checked in each direction (source and candidate) across all runs, **144 paired anchors** (288 source/candidate crop comparisons against independent Python slicing of separately decoded full RGB frames). Original deterministic glyphs, static terminal UI, tiny text, moving cursor/status and a known bright final-frame marker (dark in prior frame); no installed font or external recording. The final marker is a specific synthetic event, **not** evidence of real-world text legibility.

| Selected actual fixture | Frames / nominal duration | Cap bytes → candidate bytes (tight) |
|---|---:|---:|
| 3840×2160 short, 4 fps | 8 / 2 s | 522,547 → 348,805 |
| 1280×720 static, 2 fps | 120 / 60 s | 870,912 → 395,321 |
| 320×160 sparse, 2 fps | 360 / 180 s | 756,000 → 103,908 |

The full corpus includes 720p/1080p, a short 4K test (not a 4K long-motion claim), variable intervals, 30fps short recording, 30/60/180s sparse clips, FFV1/MP4/MOV/WebM (VP8/VP9), compatible H.264 wrapper remux, AAC/PCM silence, explicit mute, ordinary metadata tag removal, two-pass encoding, and multiple anchor checks. Result modes: 61 encodes, 9 remuxes, 2 byte copies. A/V playback is not inferred from silent test: audio validation covers stream presence/removal and candidate decode, not speech intelligibility or full lip-sync.

Every accepted case checked actual bytes at or below cap, SHA-256 source invariance and candidate identity, video codec/pixel format/dimensions/audio, source/candidate decoded count, entire normalized presentation timestamp sequence (≤5ms), anchor indices and independent exact RGB crops, bright final/dark previous frame, no partially staged completed case, explicit refusal without confirmation, share SHA, allowlisted output of clip+receipt (receipt no original name/path/text/hash). Ordinary supplied tag was checked absent in the designated strip case. Full decoded counts are from engine; independent FFprobe and FFmpeg RGB decoding share the upstream codec family, not independent decoder certification.

Observed local preflight-only wall time across the heterogeneous short/sparse fixtures: 0.831–3.508s (median 0.901s); excludes fixture generation and independent test oracle time. These favorable synthetic measurements are diagnostic only. They are not a competitor benchmark, production throughput claim, user time saved, 10-minute 4K result or percentile performance guarantee.

- Reproduce on trusted local helpers: `python tests/stable_corpus.py --cli target/release/bugclipcheck.exe --ffmpeg ABS_FFMPEG --ffprobe ABS_FFPROBE --results corpus.json` (sequential, ≤2 media thread settings, bounded helper timeouts, temporary synthetic sources).
- [Machine-readable 72-case Windows results](STABLE_CORPUS.json). The Windows and Ubuntu CI workflow runs the corpus again on hosted runners; the push-only packaging job independently repeats it on the built package compiler before attestation. Check exact branch/commit CI and provenance for hosted results; this local evidence does not itself claim a hosted run passed.

## Honest limits

- Stable is limited to supported, self-contained completed local SDR clips, square-pixel even geometry, one video and up to one audio stream, monotonic timestamps, documented size/duration and performance bounds. HDR/rotation/non-square/multiple tracks/invalid or infeasible caps explicitly reject rather than silently alter evidence. No full editing, capture, individual frame OCR, media upload, telemetry or automatic readability/PII clearance.
- Explicit helper fingerprints, allowlisted formats/protocols, local path/reparse checks and Windows Job Object/cancel controls reduce risk but are not a malicious-media sandbox or a forensic signing system. Keep helpers current and trusted; local race/hostile helper adversarial coverage is not exhaustive. No known-vulnerability-free claim.
- Any user approval is a human self-attestation. The synthetic harness does not simulate real user judgement or establish text readability, privacy sanitization, externally signed evidence or real destination attachment acceptance. Do not share private review folders. Share only after reviewing all anchors, the entire clip and destination policies.
- Wider real-world corpus, slow hardware, full-motion long 4K, professional security review, external users, authentic per-monitor DPI hardware/accessibility, malware-isolation and code signing are explicitly unverified or out of scope. No cost-incurring signing or automatic helper installation.
