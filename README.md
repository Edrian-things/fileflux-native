# FileFlux Native

A Windows desktop app for compressing videos, converting files, extracting audio and transcribing recordings. Rust and egui manage the queue and launch FFmpeg directly for compression. Python workers handle specialized conversions and transcription on demand.

![FileFlux video compression queue and output controls](docs/compression.png)

## Build and run

Use stable Rust for Windows with the MSVC toolchain, Visual Studio C++ Build Tools, the Windows SDK, Python 3.13, FFmpeg and FFprobe. Make both media tools available on PATH. In PowerShell, from the repository root, run

```powershell
py -3.13 -m venv .venv
.\.venv\Scripts\python.exe -m pip install -r requirements.txt
.\.venv\Scripts\python.exe -B configure.py
cargo run --release --locked
```

For desktop and Start menu shortcuts, close the app after the release build and run `.\Install.ps1`. Keep the checkout in its build location. Rebuild after moving the project because the app uses the build path to find its Python worker.

## Quick start

1. Choose **Compress video**, **Convert files**, **Extract audio** or **Transcribe**. Drag files into the window, press Ctrl+O, or add a folder. A folder adds its direct files.
2. Click a queue row to adjust the output for that file. **Apply to all** copies the selected settings to compatible pending items, including the selected track and trim. Check the per-file settings when working with mixed sources.
3. Choose **Change** beside Save to for a different destination. Press the main action button or Ctrl+Enter to start all ready files in the current tool. Keep this window open while the queue runs. You can minimize it.
4. Use the folder icon on a finished row to select its export in Explorer. Save a copy requires a new filename. **Save as ZIP** packs multiple finished results from this queue. Clearing the queue leaves files on disk.
5. **History** supports search, repeat and reuse. Repeat requires the source to still be accessible. Removing an entry only forgets the history record. To reclaim space, manage the exported files and any saved review data yourself.

## Video compression

For the original FileFlux defaults, use **MP4**, **Balanced**, **H.264 · Original CPU profile**, original frame rate and resolution, with audio on. CPU H.264 and H.265 use the same settings as the existing FileFlux for the corresponding presets. Higher quality, Balanced and Smaller file use CRF 21, 26 and 32 respectively. The first audio track is re-encoded to stereo AAC at 128 kbps or 96 kbps on Smaller file. Already compressed inputs may grow. Target size is an approximate two-pass H.264 encode in decimal MB.

Compression reads the video directly. Leave the original in place until processing finishes. FileFlux checks source size and modification time, holds the source read-only while encoding, writes into a unique working directory and moves a finished result into place without replacing earlier exports. Duplicate names receive numbers. Document and image tools may use a private working copy. The output destination needs enough space for temporary files and exports. A power failure may leave a partial .fileflux- folder in that destination.

**Settings → Compress two H.264 videos together** is off initially. For CPU quality presets up to 1080p the queue can run two videos when more than 4 GiB is free and Windows reports at least 12 logical processors. It can use more CPU while gaming. Lightweight audio, subtitle and small image jobs can run in pairs by default. Whisper, Target size, HEVC and GPU jobs run individually.

**Intel Quick Sync** is optional. It produces different output, and may increase size. For results matching the earlier app, keep the CPU profiles. A matching test hash means identical files for those test cases only. Video compression itself remains lossy.

## Other tools

Browse Formats for the compatible extensions. The catalog covers 141 inputs and 23 audio targets. File contents and installed encoders determine whether a route works. For transcription, select a local Whisper model and language. Use the pencil on a completed transcript to listen to segments and edit them. Save edits updates the review data. Export copy produces a new TXT, SRT, VTT, DOCX, PDF or JSON file. A new text export can be reviewed without an audio preview. Check OCR, layout and speech recognition manually.

## Optional tools and data

- The default data folder is `%LOCALAPPDATA%\FileFluxNative`. Settings, history, transcripts and exports may contain private data. Choose a local folder outside cloud sync for private work.
- For Office conversion, set `FILEFLUX_OFFICE` to a local LibreOffice `soffice.com` executable or install it under `%LOCALAPPDATA%\FileFluxNative\tools\office\program`.
- Transcription uses a local faster-whisper model in the Hugging Face cache. After adding a model, rerun `configure.py` and rebuild. Models, recordings and third-party tool installations are excluded from this repository.
- Use trusted input files. Review converted documents and transcripts before relying on them.

## Test the pipeline

```powershell
.\tests\Fixtures.ps1
.\.venv\Scripts\python.exe -I -B tests\reference.py
cargo test --release --locked -- --test-threads=1
.\.venv\Scripts\python.exe -I -B -X utf8 tests\helpers.py
```

Fixtures use generated video, noise and synthesized speech. The parity test compares outputs against the reference hashes in `reports/`. Exact byte matches can depend on the FFmpeg build. The helper suite needs the optional conversion and speech tools. To run the longer benchmarks, add `--ignored` after the Cargo test argument separator.
