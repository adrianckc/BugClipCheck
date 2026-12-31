# Preview validation · 2026-12-31 (Hong Kong)

Local Windows x64, Rust 1.101.0 MSVC, Python 3.14.0, FFmpeg and FFprobe 8.1.2, CPU/libx264. The Rust application has no non-standard crate dependency. This report describes observed Windows results; a two-OS CI workflow is provided. Consult the Actions result for the actual published commit before claiming hosted Windows/Linux parity.

**Result:** 4/4 Rust unit tests and 13/13 independent Python end-to-end cases passed; locked offline release build, formatting and Clippy (all targets, warnings denied) passed. A real Chromium headless window loaded the generated local review while offline, both PNGs reported 178×34, and the candidate link was visible. [Screenshot of that run](demo-review.png).

| Case | Independent check |
|---|---|
| Exact byte limit | Under-cap compatible MP4 at its exact byte boundary produces an identical SHA-256 and identical crops, zero encode attempts. |
| Original synthetic FFV1 UI recording → H.264 | File stat ≤ configured bytes; independent FFprobe JSON sees H.264/yuv420p, 24 frames and 3.00 s; hashes of both generated crops match independently decoded full-frame RGB pixels sliced in Python. |
| Last frame | Known bright marker exists on the final decoded frame only. Last and penultimate luminance checked against separate thresholds on source and candidate. Both report 24 decoded frames. |
| Sound | A synthetic silent PCM audio track becomes an AAC stream without adding another video. No music or third-party recordings. |
| Compatible in another wrapper | H.264 in MKV remuxed to MP4 without encode; decoded pixels match at the reference timestamp. |
| One byte oversize | Existing MP4 just above cap cannot take copy path; resulting encode must actually fit. |
| Failure isolation | Invalid bytes, valid container with damaged video payload, too-small budget, out-of-frame rectangle, timestamp at duration and nonfinite input are not published. |
| File safety | Existing directory and sentinel retained, repeated inputs detected, mixed batch processes later valid files, source SHA-256 rechecked on successful cases. |

**One witnessed sample:** 256×128, 8 fps, 24 frames; 208,529 source bytes → 27,547 output bytes with a **50,000-byte cap**, one encode attempt. At 1 second, a specific original-pixel rectangle shows **ERROR 42** before and after. The candidate retained the final-frame marker in its separate automated test. These are fixture measurements, not a speed/compression/readability claim for real clips.

The RGB crop reference is an independent algorithm and the known final marker is deliberately encoded into our generated source pixels. FFmpeg and FFprobe still share a codec ecosystem: this is **not** an independent decoder certification. No live issue tracker, actual user video, real-world readability study, HDR preservation, hardware encoding, malware sandbox, installer signing or other Windows versions were tested.

See the build commands in [README](../README.md). For the pixel oracle and fixtures, inspect [tests/e2e.py](../tests/e2e.py) in the source repository. No downloaded samples, installed fonts or external Python packages are needed for the media acceptance suite.