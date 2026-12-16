#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p .work/audio
for track in 01 02 03;do
  ffmpeg -hide_banner -loglevel error -nostdin -y -f lavfi -i "aevalsrc=0.00001*random(0)+0.00002*sin(2*PI*440*t)+0.00001*sin(2*PI*329.63*t):s=44100:d=50" -ac 2 -sample_fmt s32 -metadata title="Калибровка $track" -metadata artist="BETWEEN Music" -metadata album="Тест аудиотракта" -c:a flac ".work/audio/$track.flac"
done
clang -O2 -fobjc-arc -fblocks -mmacosx-version-min=14 native/bridge.m tests/playback.m -framework AppKit -framework MediaPlayer -framework AVFoundation -framework CoreMedia -framework CoreAudio -framework Security -framework UniformTypeIdentifiers -o .work/audio-test
.work/audio-test .work/audio/{01,02,03}.flac
