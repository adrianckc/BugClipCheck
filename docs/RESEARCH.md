# Product research · 2026-12-31 (Hong Kong)

**Decision: build a narrow bug-evidence preflight, not another general compressor.** A support engineer sending a repro needs to meet the actual byte cap and preserve the legibility of a particular error code or UI state. A codec score for the whole frame doesn't establish that those few pixels survived.

| Existing alternative | What its own material supports | Implication |
|---|---|---|
| [Shutter Encoder documentation](https://www.shutterencoder.com/documentation/) | File information, preview, queues, bitrate options, cropping and many output functions. | Recommend it instead when broad editing, trimming or format control matters most. |
| [halfsize source and README](https://github.com/YKLovePython/halfsize) | Local exact-size compression, two-pass encoding and VMAF/SSIM features. | An exact size target, local operation or numeric quality metric alone is not a differentiator. |
| [GetCompress for QA](https://getcompress.com/solutions/compress-bug-videos-for-developers-and-qa/) | Already markets local bug-report compression, target sizes, readable UI text and repeating capture workflows. | The audience/workflow is not new. Focus on reproducible handoff evidence rather than claiming to be first. |
| [FFmpeg CLI](https://ffmpeg.org/ffmpeg.html) and [FFprobe](https://ffmpeg.org/ffprobe.html) | Stream copy, filtering, encoding/decoding and stream/container inspection. | Delegate media processing; Rust coordinates file isolation, byte accounting and acceptance gates. No speed-up claim. |

The narrow testable promise: pick the **same moment and pixel rectangle**, compare before and after, and accept or reject the visible result yourself. Use byte-copy/remux for suitable material, a fixed cap for the candidate MP4, a full decode and a reproducible local report. No accounts or AI. The research records vendor claims, not independent competitor benchmarks. Market size, adoption and uniqueness are unproven; before adding GPU encoding or a timeline editor, ask QA staff to compare the review page with their existing workflow on consented clips.

**香港用戶重點：**半自動驗收嘅價值唔係「更快轉片」，而係同事開 ticket 之前，可以喺相同畫面位置核對錯誤碼。單靠位元率、影片大小或者全幅畫質評分，唔代表關鍵嗰幾個字一定清楚。以上只係以原廠資料核對功能，並非實測競品效能或用戶需求。