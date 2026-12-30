# Omni-Rust Video Studio (HyperFrames + Apple-Motion)

Editable source projects for the two 1080p MP4 films embedded on the Omni-Rust portal (`web/assets/media/`):

- **`video/launch-film/` (`27.0s`, `1920×1080`, `30fps`, `120 BPM`):** Apple-keynote product launch commercial (`8` scenes, closing hit on beat 48 at `t = 24.0s`).
- **`video/feature-demo/` (`34.0s`, `1920×1080`, `30fps`, `120 BPM`):** Guided `6`-lab interactive Playground walkthrough matching the website chapter buttons.

## Audio Regeneration (CC0, `-17.4` / `-18.5 LUFS`, `-2 dBTP`)

`video/scripts/synth_audio.py` is derived from [`IskakovDamir/apple-motion`](https://github.com/IskakovDamir/apple-motion) (`numpy` + `ffmpeg loudnorm`). Generated `.wav` files are gitignored; regenerate them before previewing or rendering:

```bash
python3 video/scripts/synth_audio.py video/launch-film/assets/audio --bpm 120 --bars 12 --seed 7 --lufs -17.4 --tp -2
python3 video/scripts/synth_audio.py video/feature-demo/assets/audio --bpm 120 --bars 16 --seed 23 --lufs -18.5 --tp -2
rm -f video/launch-film/assets/audio/music_raw.wav video/feature-demo/assets/audio/music_raw.wav
```

## Live Studio Editing & Deterministic Rendering (`heygen-com/hyperframes`)

```bash
# Open interactive frame-accurate Studio preview (point at any frame to edit)
cd video/launch-film && npx -y hyperframes@0.10.82 preview

# Verify contract (lint, runtime, layout, motion, contrast, craft, audio)
npx -y hyperframes@0.10.82 check --json

# Render raw 1080p MP4 and transcode web-optimized streaming copy
npx -y hyperframes@0.10.82 render --fps 30 --output out/raw.mp4
ffmpeg -y -i out/raw.mp4 -c:v libx264 -pix_fmt yuv420p -profile:v high -level 4.1 \
  -crf 23 -preset slow -c:a aac -b:a 128k -ar 48000 -movflags +faststart \
  ../../web/assets/media/omni-rust-launch.mp4
```

Replace `video/launch-film` with `video/feature-demo` and `omni-rust-launch.mp4` (`-crf 23`) with `omni-rust-demo.mp4` (`-crf 24`) for the 6-lab walkthrough.
