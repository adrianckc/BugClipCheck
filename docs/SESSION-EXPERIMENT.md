# Historical experimental Windows preview CLI session (local candidate only)

Preserved CLI-only experiment; the later local opt-in [GUI integration](GUI-SESSION-EXPERIMENT.md) is not described by the historical conclusion.

No default UI, normal `frame`, preparation, verification, or approval/export behavior is changed. The experimental path is deliberately separate from the stable GUI.

```
bugclipcheck frame-session --ffmpeg ABS --ffprobe ABS --ffmpeg-sha256 HASH --ffprobe-sha256 HASH --input FILE --cancel-file NEW_LOCAL_PATH
```

Supply one bounded UTF-8 JSON array per newline via stdin, e.g. `[0.0,"C:\\local\\new-frame.png"]` followed by `[3.125,"C:\\local\\next-frame.png"]`. Every request creates a new local PNG only, returns the original frame metadata JSON, then waits for the next request. Unknown/invalid requests, source change, mismatched helper fingerprint, cancellation or media error abort the session; restart on an immutable local copy. EOF closes the process. Source path and helper identity are fixed per session, no source or helper history is written.

The first request still uses the existing **complete** validated timeline (maximum 72,000 timestamps) and metadata. Each later request reopens and locks the readable local source, checks volume/file identity, length, creation/modification/change stamps and a full SHA-256 of its contents against the first request. Each request also rehashes both selected media helper binaries as before. One bounded source hash worker overlaps the independent helper hash checks; media execution waits for both checks. Source locks exist only during a request and deny normal Windows write/delete sharing; file identity and metadata are rechecked after the actual decode, and a failed frame is not returned. This is not a sandbox or protection against all privileged filesystem attacks. The original selected-frame RGB conversion and PNG helper command are unchanged; no frame cache, seek approximation, reduced accuracy, GPU dependence, or persistent timeline is used. The current preview decode still starts from the exact original frame index, so late anchor decode costs remain.

Preview is not approval/technical export validity. Existing prepare continues to independently verify candidate media, timing, bytes, crops, playback and source hash. Human approval remains required. The new process and cancellation lifecycle are not wired to WinForms. Linux session is intentionally unavailable pending native filesystem guard verification. Do not publish or make this interface the default without independent gates.

