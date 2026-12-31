# BugClipCheck：分享錄影片之前，先睇清楚錯誤碼

v0.1.0 Preview，Windows x64 便攜 CLI，另有本機 HTML 對照頁，唔係圖形轉片工具。唔會自動上傳，唔需要帳戶。用途係將已錄好嘅 bug 示範變成符合實際附件上限嘅 MP4，同時俾收件人睇清指定畫面細節。只係要壓細影片而唔需要驗收，現有通用工具可能更方便。

**試用：**解壓 ZIP，開 PowerShell，將以下兩個路徑換成你信任嘅 FFmpeg／FFprobe 真正執行檔。ZIP 已附自製、無聲嘅測試影片 `example.mkv`，唔附編碼器。

```powershell
.\bugclipcheck.exe --ffmpeg "C:\Tools\ffmpeg\bin\ffmpeg.exe" --ffprobe "C:\Tools\ffmpeg\bin\ffprobe.exe" --max-bytes 50000 --at 1 --region 16,28,178,34 --out .\review-demo -- .\example.mkv
```

- `--max-bytes` 係影片實際位元組上限，唔係 MiB。 `--at 1` 係第 1 秒。`--region` 依次係由原畫面左上角計嘅 X、Y、闊、高，全部用偶數。
- 開 `review-demo\case-001\review.html`，對住兩張圖逐個字比較「ERROR 42」，再播放整段影片。程式驗證咗位元組數、格式、長度及整段可解碼；**文字是否清楚一定要自己判斷**。唔清楚就加大上限，或者重新錄製。
- 達標嘅相容 MP4 直接逐位元組複製；其他支援容器會先嘗試無損搬移相容串流；真係需要先重新編碼。最多試三個碼率，仍然超額就唔會交付嗰段。原檔唔改，輸出目錄必須未存在。
- 多條同款畫面可以喺 `--` 後加多個檔案，一次最多 32 條。失敗嗰條唔會影響其他；不同時間或位置要分開執行。
- 唔會替你遮蓋個資或清除所有 metadata。預覽圖本身可以包含同一份私隱資料；檢查完整段片先自行分享。
- 只收本機完整錄影片，最多 10 分鐘、4 GB、4096×2160，限一條主畫面及最多一條聲軌；不支援旋轉、非方形像素、字幕等附加串流。電腦太慢或檔案過大可因逾時失敗。唔好處理不明來歷檔案。首版只測 CPU；無 GPU／OCR／裝好就上傳嘅功能。可執行檔未簽署。

[英文說明及測試](README.md) · [研究比較](docs/RESEARCH.md) · [驗收範圍](docs/VALIDATION.md)