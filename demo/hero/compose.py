import argparse
import json
import math
import os
import re
import shutil
import subprocess
import sys

from PIL import Image, ImageDraw, ImageFont, ImageSequence

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import term

W, H = 1280, 720
BAND_BG = (17, 17, 20)
RED = (255, 92, 92)
GREEN = (94, 224, 122)
WHITE = (240, 240, 236)
GREY = (160, 160, 168)
BANNER = re.compile(r"Claude Code v\d|·\s*Claude\s+(Max|Pro|Ultra|Team|Enterprise)|API Usage|login expires|/login to renew|organization|▐▛|▝▜")
RULE = re.compile(r"─{20,}")


def sh(cmd):
    return subprocess.run(cmd, check=True, capture_output=True, text=True).stdout


def ease(x):
    x = max(0.0, min(1.0, x))
    return x * x * (3 - 2 * x)


def font(name, size):
    return ImageFont.truetype(os.path.join(term.FONT_DIR, name), size)


class Level:
    def __init__(self, ledge, path, work, tag, strip_top):
        self.path = path
        p = subprocess.run([ledge, "check", path, "--json"], capture_output=True, text=True)
        self.report = json.loads(p.stdout)
        self.text = subprocess.run([ledge, "check", path], capture_output=True, text=True).stdout
        png = os.path.join(work, tag + ".png")
        sh([ledge, "render", path, "-o", png, "--scale", "1"])
        self.tile = Image.open(png).width // self.report["width"]
        self.map_h = self.report["height"] * self.tile
        self.strip_top = strip_top
        self.png = self.crop(Image.open(png).convert("RGB"))

    def crop(self, im):
        top = self.strip_top if im.height > self.map_h else 0
        return im.crop((0, top, im.width, top + self.map_h))

    def run_frames(self, ledge, work, tag):
        gif = os.path.join(work, tag + "-run.gif")
        sh([ledge, "render", self.path, "-o", gif, "--scale", "1"])
        g = Image.open(gif)
        out = []
        for fr in ImageSequence.Iterator(g):
            out.append((self.crop(fr.convert("RGB")), fr.info.get("duration", 50) / 1000.0))
        return out

    def first_error(self):
        for d in self.report.get("diagnostics", []):
            if d.get("severity") == "error":
                return d
        return None


def fit_level(im, area_w, area_h, focus=None):
    k = max(1, math.ceil(area_w / im.width))
    while k > 1 and im.height * k > area_h * 1.6:
        k -= 1
    big = im.resize((im.width * k, im.height * k), Image.NEAREST)
    fx = big.width / 2 if focus is None else focus[0] * k
    fy = big.height / 2 if focus is None else focus[1] * k
    x0 = int(min(max(fx - area_w / 2, 0), max(big.width - area_w, 0))) if big.width > area_w else -(area_w - big.width) // 2
    y0 = int(min(max(fy - area_h / 2, 0), max(big.height - area_h, 0))) if big.height > area_h else -(area_h - big.height) // 2
    canvas = Image.new("RGB", (area_w, area_h), BAND_BG)
    canvas.paste(big, (-x0, -y0))
    return canvas


def label_frame(level_img, lines, band_h, focus=None):
    frame = Image.new("RGB", (W, H), BAND_BG)
    frame.paste(fit_level(level_img, W, H - band_h, focus), (0, band_h))
    d = ImageDraw.Draw(frame)
    y = 0
    sizes = [l[2] for l in lines]
    total = sum(round(s * 1.08) for s in sizes)
    y = (band_h - total) // 2
    for text, col, size, weight in [(l[0], l[1], l[2], l[3]) for l in lines]:
        f = font(weight, size)
        bbox = d.textbbox((0, 0), text, font=f)
        tw = bbox[2] - bbox[0]
        if tw > W - 64:
            f = font(weight, int(size * (W - 64) / tw))
        d.text((40, y + round(size * 0.86)), text, font=f, fill=col, anchor="ls")
        y += round(size * 1.08)
    return frame


class TermScene:
    def __init__(self, cast, size):
        self.T = term.Term(cast)
        self.F = term.Fonts(size)
        self.cache = {}
        self.ratio = (self.F.cw / self.F.lh) * (H / W)

    def resolve(self, ref, after=0.0):
        if isinstance(ref, (int, float)):
            return float(ref)
        if isinstance(ref, str):
            return self.T.markers[ref]
        base = self.resolve(ref["after"], after) if "after" in ref else after
        t = self.T.first_time(ref["text"], after=base, below=ref.get("below"))
        if t is None:
            raise SystemExit("text not found on screen: " + ref["text"])
        return t + ref.get("plus", 0.0)

    def frame_at(self, t):
        self.T.seek(t)
        key = self.T.i
        if key not in self.cache:
            lines = self.T.lines()
            rules = [r for r, l in enumerate(lines) if RULE.fullmatch(l.strip() or "x")]
            bottom = rules[-1] if rules else len(lines) - 1
            top_rule = rules[-2] if len(rules) >= 2 else max(0, bottom - 2)
            banner = [r for r in range(top_rule) if BANNER.search(lines[r])]
            lo = max(banner) + 1 if banner else 0
            self.cache = {key: ((lo, top_rule, bottom), lines)}
        return self.cache[key]

    def camera(self, spec, t):
        (lo, top_rule, bottom), lines = self.frame_at(t)
        cols = self.T.cols
        if spec == "full" or spec == "input":
            w = cols + 2
            h = w * self.ratio
            if spec == "full":
                return (-1.0, bottom + 1.4 - h, w)
            mid = (top_rule + bottom + 1) / 2
            return (-1.0, mid - h / 2, w)
        w = float(spec.get("cols", 44))
        h = w * self.ratio
        rows = self.T.find(spec["zoom"], spec.get("below"))
        if not rows:
            return self.camera("full", t)
        r = rows[-1]
        y0 = r - spec.get("above", h * 0.6) + spec.get("shift", 0)
        y0 = min(y0, bottom + 1.4 - h)
        if "x0" in spec:
            x0 = float(spec["x0"])
        else:
            x0 = max(0, len(lines[r]) - len(lines[r].lstrip()) - 2)
        return (x0, y0, w)

    def shoot(self, t, cam):
        (lo, _, bottom), _ = self.frame_at(t)
        x0, y0, w = cam
        h = w * self.ratio
        r0 = max(lo, math.floor(y0))
        r1 = min(bottom + 1, math.ceil(y0 + h) + 1)
        pw, ph = w * self.F.cw, h * self.F.lh
        canvas = Image.new("RGB", (int(math.ceil(pw)), int(math.ceil(ph))), term.BG)
        if r1 > r0:
            strip = self.T.render(self.F, rows=(r0, r1))
            canvas.paste(strip, (int(round(-x0 * self.F.cw)), int(round((r0 - y0) * self.F.lh))))
        return canvas.resize((W, H), Image.LANCZOS)


def lerp_cam(a, b, k):
    return tuple(a[i] + (b[i] - a[i]) * k for i in range(3))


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
    lvl_name = cut.get("level_file", run["levels"][0])
    strip = cut.get("level", {}).get("strip_top", 11)
    before = Level(a.ledge, os.path.join(take, "before", lvl_name), work, "before", strip)
    after = Level(a.ledge, os.path.join(take, "after", lvl_name), work, "after", strip)
    open(os.path.join(work, "check-before.txt"), "w").write(before.text)
    open(os.path.join(work, "check-after.txt"), "w").write(after.text)
    band = cut.get("band_h", 196)
    err = before.first_error()
    detail = err["message"] if err else before.report["summary"]
    m = re.search(cut.get("detail_rx", r"needs .*"), detail)
    detail = m.group(0) if m else detail
    detail = re.sub(r"\s*\(from \([^)]*\)\)$", "", detail)
    focus = None
    if err and "at" in err and cut.get("focus_error", False):
        focus = ((err["at"][0] + 0.5) * before.tile, (err["at"][1] + 0.5) * before.tile)
    f_before = label_frame(before.png, [
        (before.report["summary"], RED, cut.get("verdict_px", 92), "JetBrainsMono-ExtraBold.ttf"),
        (detail, WHITE, cut.get("detail_px", 52), "JetBrainsMono-Bold.ttf"),
    ], band, focus)
    edits = sum(1 for l in open(os.path.join(take, "transcript.jsonl")) for c in json.loads(l)["content"] if c["type"] == "tool_use" and c["name"].endswith("level_edit"))
    after_lines = [
        (after.report["summary"], GREEN, cut.get("after_px", 64), "JetBrainsMono-ExtraBold.ttf"),
        (cut.get("after_note", "after {n} level_edit call by Claude Code").format(n=edits), GREY, cut.get("note_px", 40), "JetBrainsMono-Bold.ttf"),
    ]
    run_frames = after.run_frames(a.ledge, work, "after")
    f_after = label_frame(run_frames[0][0] if run_frames else after.png, after_lines, band)

    timeline = []
    log = []

    def add(img, dur, what):
        n = max(1, round(dur * fps))
        start = len(timeline)
        timeline.extend([img] * n)
        log.append({"scene": what, "start_s": round(start / fps, 3), "dur_s": round(n / fps, 3)})

    add(f_before, cut.get("payoff_s", 1.5), "payoff: broken level, label from ledge check --json")

    ts = TermScene(os.path.join(take, "session.cast"), cut.get("term_font", 44))
    prev_cam = None
    t_prev = 0.0
    start = len(timeline)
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
            last_cam = cam
        prev_cam = last_cam
        t_prev = t1
        log.append({"scene": "terminal " + shot["name"], "start_s": round(first / fps, 3), "dur_s": round(n / fps, 3),
                    "source_s": [round(t0, 3), round(t1, 3)], "speed": round((t1 - t0) / (n / fps), 2) if t1 > t0 else "hold"})

    add(f_after, cut.get("after_hold_s", 0.7), "fixed level, label from ledge check --json")
    total_run = sum(d for _, d in run_frames)
    run_budget = cut.get("run_max_s", 3.6)
    speed = max(1.0, total_run / run_budget)
    acc, k = 0.0, 0
    run_start = len(timeline)
    t = 0.0
    while t < total_run:
        while k + 1 < len(run_frames) and acc + run_frames[k][1] <= t:
            acc += run_frames[k][1]
            k += 1
        timeline.append(label_frame(run_frames[k][0], after_lines, band))
        t += speed / fps
    log.append({"scene": "solver replay (ledge render gif)", "start_s": round(run_start / fps, 3), "dur_s": round((len(timeline) - run_start) / fps, 3), "speed": round(speed, 2)})
    add(timeline[-1], cut.get("end_hold_s", 0.5), "end hold")

    for i, img in enumerate(timeline):
        img.save(os.path.join(frames_dir, f"{i:05d}.png"))
    mp4 = os.path.join(out, cut.get("mp4", "hero.mp4"))
    gif = os.path.join(out, cut.get("gif", "hero.gif"))
    sh(["ffmpeg", "-v", "error", "-y", "-framerate", str(fps), "-i", os.path.join(frames_dir, "%05d.png"),
        "-c:v", "libx264", "-preset", "slow", "-crf", str(cut.get("crf", 18)), "-pix_fmt", "yuv420p", "-movflags", "+faststart", mp4])
    gfps = cut.get("gif_fps", 15)
    gw = cut.get("gif_width", 1280)
    sh(["ffmpeg", "-v", "error", "-y", "-i", mp4, "-vf",
        f"fps={gfps},scale={gw}:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors={cut.get('gif_colors', 128)}:stats_mode=full[p];[b][p]paletteuse=dither={cut.get('gif_dither', 'sierra2_4a')}",
        "-loop", "0", gif])
    meta = {"frames": len(timeline), "fps": fps, "duration_s": round(len(timeline) / fps, 3),
            "mp4_bytes": os.path.getsize(mp4), "gif_bytes": os.path.getsize(gif), "scenes": log,
            "label_before": [before.report["summary"], detail], "label_after": [l[0] for l in after_lines]}
    json.dump(meta, open(os.path.join(out, "hero.json"), "w"), indent=1)
    print(json.dumps(meta, indent=1))


def review(a):
    meta = json.load(open(os.path.join(a.out, "hero.json")))
    rdir = os.path.join(a.out, "review")
    shutil.rmtree(rdir, ignore_errors=True)
    os.makedirs(rdir)
    times = [0.0] + [s["start_s"] + s["dur_s"] * 0.85 for s in meta["scenes"]]
    for i, t in enumerate(times):
        for w in (1280, 830, 358):
            sh(["ffmpeg", "-v", "error", "-y", "-ss", f"{t:.3f}", "-i", os.path.join(a.out, "hero.mp4"), "-frames:v", "1",
                "-vf", f"scale={w}:-1:flags=lanczos", os.path.join(rdir, f"f{i:02d}_t{t:05.2f}_{w}.png")])
    sh(["ffmpeg", "-v", "error", "-y", "-i", os.path.join(a.out, "hero.gif"), "-frames:v", "1", os.path.join(rdir, "gif-frame0.png")])
    print("\n".join(sorted(os.listdir(rdir))))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("cmd", choices=["build", "review"])
    ap.add_argument("--take")
    ap.add_argument("--cut")
    ap.add_argument("--ledge")
    ap.add_argument("--out", required=True)
    a = ap.parse_args()
    build(a) if a.cmd == "build" else review(a)


if __name__ == "__main__":
    main()
