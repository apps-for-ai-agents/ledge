import argparse
import glob
import json
import os
import re
import shutil
import subprocess

from PIL import Image, ImageDraw

import compose
from compose import W, H, BAND_BG, RED, GREEN, WHITE, GREY, font, sh, ease, lerp_cam, TermScene


def fit_image(im, area_w, area_h):
    k = min(area_w / im.width, area_h / im.height)
    big = im.resize((round(im.width * k), round(im.height * k)), Image.LANCZOS)
    canvas = Image.new("RGB", (area_w, area_h), BAND_BG)
    canvas.paste(big, ((area_w - big.width) // 2, (area_h - big.height) // 2))
    return canvas, k, ((area_w - big.width) // 2, (area_h - big.height) // 2)


def godot_frame(img, lines, band_h, boxes=(), tag="Godot 4.8"):
    frame = Image.new("RGB", (W, H), BAND_BG)
    pic, k, off = fit_image(img, W, H - band_h)
    d = ImageDraw.Draw(pic)
    for (x, y, w, h) in boxes:
        x0, y0 = off[0] + (x - w / 2) * k, off[1] + (y - h / 2) * k
        x1, y1 = x0 + w * k, y0 + h * k
        for i, c in enumerate([(20, 20, 24), RED, RED, RED, (20, 20, 24)]):
            d.rectangle([x0 - 6 + i, y0 - 6 + i, x1 + 6 - i, y1 + 6 - i], outline=c)
    if tag:
        f = font("JetBrainsMono-Bold.ttf", 26)
        tw = d.textbbox((0, 0), tag, font=f)[2]
        d.rectangle([off[0] + 12, off[1] + 12, off[0] + 32 + tw, off[1] + 56], fill=(20, 20, 24))
        d.text((off[0] + 22, off[1] + 46), tag, font=f, fill=WHITE, anchor="ls")
    frame.paste(pic, (0, band_h))
    dd = ImageDraw.Draw(frame)
    sizes = [l[2] for l in lines]
    total = sum(round(s * 1.08) for s in sizes)
    y = (band_h - total) // 2
    for text, col, size, weight in lines:
        f = font(weight, size)
        bbox = dd.textbbox((0, 0), text, font=f)
        tw = bbox[2] - bbox[0]
        if tw > W - 64:
            f = font(weight, int(size * (W - 64) / tw))
        dd.text((40, y + round(size * 0.86)), text, font=f, fill=col, anchor="ls")
        y += round(size * 1.08)
    return frame


def build(a):
    cut = json.load(open(a.cut))
    fps = cut.get("fps", 30)
    take = os.path.abspath(a.take)
    out = os.path.abspath(a.out)
    work = os.path.join(out, "work")
    frames_dir = os.path.join(work, "frames")
    shutil.rmtree(work, ignore_errors=True)
    os.makedirs(frames_dir)
    run = json.load(open(os.path.join(take, "run.json")))
    lvl = cut.get("level_file", run["levels"][0])
    rb = json.loads(subprocess.run([a.ledge, "check", os.path.join(take, "before", lvl), "--json"], capture_output=True, text=True).stdout)
    ra = json.loads(subprocess.run([a.ledge, "check", os.path.join(take, "after", lvl), "--json"], capture_output=True, text=True).stdout)
    err = next(d for d in rb["diagnostics"] if d.get("severity") == "error")
    g = err["godot"]
    jv = rb["godot"]["jump"]
    detail = f"{g['node']} needs a {round(g['needs_rise_px'])} px jump. {jv['name']} {jv['value']} rises {round(g['rise_px'])} px."
    band = cut.get("band_h", 196)
    flag_box = (g["at_px"][0], g["at_px"][1] - cut.get("flag_dy", 4), cut.get("flag_w", 32), cut.get("flag_h", 48))
    before_img = Image.open(a.godot_before).convert("RGB")
    f_before = godot_frame(before_img, [
        (rb["summary"], RED, cut.get("verdict_px", 92), "JetBrainsMono-ExtraBold.ttf"),
        (detail, WHITE, cut.get("detail_px", 46), "JetBrainsMono-Bold.ttf"),
    ], band, boxes=[flag_box])
    edits = sum(1 for l in open(os.path.join(take, "transcript.jsonl")) for c in json.loads(l)["content"] if c["type"] == "tool_use" and c["name"].endswith("level_edit"))
    after_lines = [
        (ra["summary"], GREEN, cut.get("after_px", 64), "JetBrainsMono-ExtraBold.ttf"),
        (cut.get("after_note", "Ledge's winning inputs, replayed in Godot 4.8"), GREY, cut.get("note_px", 40), "JetBrainsMono-Bold.ttf"),
    ]
    timeline, log = [], []

    def add(img, dur, what):
        n = max(1, round(dur * fps))
        start = len(timeline)
        timeline.extend([img] * n)
        log.append({"scene": what, "start_s": round(start / fps, 3), "dur_s": round(n / fps, 3)})

    add(f_before, cut.get("payoff_s", 2.0), "payoff: the Godot scene rendered by Godot 4.8, label from ledge check --json")
    ts = TermScene(os.path.join(take, "session.cast"), cut.get("term_font", 40))
    prev_cam, t_prev = None, 0.0
    for shot in cut["shots"]:
        if "at" in shot:
            t0 = t1 = ts.resolve(shot["at"], t_prev)
        else:
            t0 = ts.resolve(shot["from"], t_prev)
            t1 = ts.resolve(shot["to"], t0)
        n = max(1, round(shot["dur"] * fps))
        move = max(1, round(shot.get("move_s", 0.35) * fps))
        first = len(timeline)
        for k in range(n):
            t = t0 + (t1 - t0) * (k / max(1, n - 1)) if t1 > t0 else t0
            target = ts.camera(shot["cam"], t)
            cam = target if prev_cam is None else lerp_cam(prev_cam, target, ease((k + 1) / move))
            timeline.append(ts.shoot(t, cam))
            last = cam
        prev_cam, t_prev = last, t1
        log.append({"scene": "terminal " + shot["name"], "start_s": round(first / fps, 3), "dur_s": round(n / fps, 3),
                    "source_s": [round(t0, 3), round(t1, 3)], "speed": round((t1 - t0) / (n / fps), 2) if t1 > t0 else "hold"})
    gframes = sorted(glob.glob(os.path.join(a.godot_frames, "*.png")))
    start = len(timeline)
    for p in gframes:
        timeline.append(godot_frame(Image.open(p).convert("RGB"), after_lines, band))
    log.append({"scene": "Godot 4.8 replaying the solver's inputs (one frame per 2 physics ticks)", "start_s": round(start / fps, 3), "dur_s": round((len(timeline) - start) / fps, 3)})
    add(timeline[-1], cut.get("end_hold_s", 1.2), "end hold")
    for i, img in enumerate(timeline):
        img.save(os.path.join(frames_dir, f"{i:05d}.png"))
    mp4 = os.path.join(out, "hero.mp4")
    gif = os.path.join(out, "hero.gif")
    sh(["ffmpeg", "-v", "error", "-y", "-framerate", str(fps), "-i", os.path.join(frames_dir, "%05d.png"),
        "-c:v", "libx264", "-preset", "slow", "-crf", str(cut.get("crf", 18)), "-pix_fmt", "yuv420p", "-movflags", "+faststart", mp4])
    gfps, gw = cut.get("gif_fps", 15), cut.get("gif_width", 960)
    sh(["ffmpeg", "-v", "error", "-y", "-i", mp4, "-vf",
        f"fps={gfps},scale={gw}:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors={cut.get('gif_colors', 128)}:stats_mode=full[p];[b][p]paletteuse=dither={cut.get('gif_dither', 'sierra2_4a')}",
        "-loop", "0", gif])
    meta = {"frames": len(timeline), "fps": fps, "duration_s": round(len(timeline) / fps, 3), "mp4_bytes": os.path.getsize(mp4),
            "gif_bytes": os.path.getsize(gif), "scenes": log, "label_before": [rb["summary"], detail], "label_after": [l[0] for l in after_lines], "edits": edits}
    json.dump(meta, open(os.path.join(out, "hero.json"), "w"), indent=1)
    print(json.dumps(meta, indent=1))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("cmd", choices=["build", "review"])
    ap.add_argument("--take")
    ap.add_argument("--cut")
    ap.add_argument("--ledge")
    ap.add_argument("--godot-before")
    ap.add_argument("--godot-frames")
    ap.add_argument("--out", required=True)
    a = ap.parse_args()
    if a.cmd == "build":
        build(a)
    else:
        compose.review(a)


if __name__ == "__main__":
    main()
