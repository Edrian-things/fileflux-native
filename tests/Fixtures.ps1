$ErrorActionPreference = 'Stop'
$qa = Join-Path (Split-Path -Parent $PSScriptRoot) 'qa'
if (-not (Test-Path -LiteralPath $qa)) {New-Item -Path $qa -ItemType Directory | Out-Null}
$ffmpeg = 'C:\ProgramData\chocolatey\lib\ffmpeg\tools\ffmpeg\bin\ffmpeg.exe'
if (-not (Test-Path -LiteralPath $ffmpeg)) { $ffmpeg = (Get-Command ffmpeg.exe -CommandType Application -ErrorAction Stop).Source }
if (-not (Test-Path -LiteralPath "$qa\Motion test.mp4")) {
 & $ffmpeg -nostdin -v error -f lavfi -i "testsrc2=size=1280x720:rate=30" -f lavfi -i "anoisesrc=color=pink:r=48000:amplitude=0.01:seed=123" -t 18 -c:v libx264 -preset ultrafast -crf 14 -c:a aac -ac 2 "$qa\Motion test.mp4"
 if ($LASTEXITCODE -ne 0) {throw 'Could not generate 720p test clip'}
}
if (-not (Test-Path -LiteralPath "$qa\Long test.mp4")) {
 & $ffmpeg -v error -nostdin -f lavfi -i "testsrc2=size=1920x1080:rate=30" -f lavfi -i "anoisesrc=color=pink:r=48000:amplitude=0.01:seed=323" -t 60 -c:v libx264 -threads 6 -preset ultrafast -crf 14 -c:a aac -ac 2 "$qa\Long test.mp4"
 if ($LASTEXITCODE -ne 0) {throw 'Could not generate 1080p test clip'}
}
if (-not (Test-Path -LiteralPath "$qa\voice.wav")) {
 Add-Type -AssemblyName System.Speech
 $speech=New-Object System.Speech.Synthesis.SpeechSynthesizer
 try {$speech.SetOutputToWaveFile("$qa\voice.wav");$speech.Speak("The quick brown fox jumps over the lazy dog. This is a local file conversion test. One two three four five.")} finally {$speech.Dispose()}
}
