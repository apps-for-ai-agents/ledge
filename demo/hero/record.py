import argparse
import codecs
import fcntl
import glob
import json
import os
import pty
import random
import re
import select
import shutil
import signal
import struct
import subprocess
import sys
import termios
import time
import uuid

CLAUDE = os.path.expanduser("~/.local/bin/claude")

QUIET_ENV = {
    "IS_DEMO": "1",
    "DISABLE_AUTOUPDATER": "1",
    "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC": "1",
    "CLAUDE_CODE_DISABLE_AGENT_VIEW": "1",
    "CLAUDE_CODE_DISABLE_ALTERNATE_SCREEN": "1",
    "CLAUDE_CODE_DISABLE_CLAUDE_MDS": "1",
    "CLAUDE_CODE_DISABLE_AUTO_MEMORY": "1",
    "CLAUDE_CODE_DISABLE_FEEDBACK_SURVEY": "1",
    "CLAUDE_CODE_DISABLE_TERMINAL_TITLE": "1",
    "CLAUDE_CODE_HIDE_CWD": "1",
}


def build_env(cols, rows):
    env = {k: os.environ[k] for k in ("HOME", "USER", "LOGNAME", "TMPDIR") if k in os.environ}
    env.update(
        TERM="xterm-256color",
        COLORTERM="truecolor",
        LANG="en_US.UTF-8",
        LC_ALL="en_US.UTF-8",
        SHELL="/bin/zsh",
        PATH="/usr/bin:/bin:/usr/sbin:/sbin",
        COLUMNS=str(cols),
        LINES=str(rows),
    )
    env.update(QUIET_ENV)
    return env


class Session:
    def __init__(self, args, cwd, env, cols, rows):
        self.cols, self.rows = cols, rows
        self.t0 = None
        self.events = []
        self.decoder = codecs.getincrementaldecoder("utf-8")("replace")
        self.tail = ""
        self.last_out = time.time()
        pid, fd = pty.fork()
        if pid == 0:
            fcntl.ioctl(0, termios.TIOCSWINSZ, struct.pack("HHHH", rows, cols, 0, 0))
            os.chdir(cwd)
            os.execve(args[0], args, env)
        fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", rows, cols, 0, 0))
        self.pid, self.fd = pid, fd
        self.t0 = time.time()
        self.alive = True

    def now(self):
        return time.time() - self.t0

    def answer_queries(self, s):
        if "\x1b[c" in s or "\x1b[0c" in s:
            os.write(self.fd, b"\x1b[?62;22c")
        if "\x1b[>0q" in s:
            os.write(self.fd, b"\x1bP>|xterm(388)\x1b\\")
        if "\x1b]11;?" in s:
            os.write(self.fd, b"\x1b]11;rgb:1e1e/1e1e/1e1e\x1b\\")
        if "\x1b]10;?" in s:
            os.write(self.fd, b"\x1b]10;rgb:e5e5/e5e5/e5e5\x1b\\")

    def pump(self, seconds):
        end = time.time() + seconds
        while self.alive and time.time() < end:
            r, _, _ = select.select([self.fd], [], [], 0.02)
            if not r:
                continue
            try:
                b = os.read(self.fd, 65536)
            except OSError:
                b = b""
            if not b:
                self.alive = False
                break
            s = self.decoder.decode(b)
            if s:
                self.events.append([round(self.now(), 6), "o", s])
                self.tail = (self.tail + s)[-20000:]
                self.last_out = time.time()
                self.answer_queries(s)

    def send(self, data):
        if not self.alive:
            return
        self.events.append([round(self.now(), 6), "i", data])
        try:
            os.write(self.fd, data.encode())
        except OSError:
            self.alive = False

    def marker(self, label):
        self.events.append([round(self.now(), 6), "m", label])

    def wait_for(self, pattern, timeout):
        end = time.time() + timeout
        rx = re.compile(pattern)
        while time.time() < end and self.alive:
            if rx.search(strip_ansi(self.tail)):
                return True
            self.pump(0.1)
        return False

    def wait_quiet(self, quiet, timeout):
        end = time.time() + timeout
        while time.time() < end and self.alive:
            self.pump(0.1)
            if time.time() - self.last_out >= quiet:
                return True
        return False

    def type_text(self, text, rng, cps):
        base = 1.0 / cps
        for ch in text:
            self.send(ch)
            d = base * rng.uniform(0.55, 1.45)
            if ch in " ,.":
                d += base * rng.uniform(0.3, 1.2)
            self.pump(d)

    def stop(self, timeout):
        end = time.time() + timeout
        while time.time() < end:
            self.pump(0.2)
            try:
                p, _ = os.waitpid(self.pid, os.WNOHANG)
            except ChildProcessError:
                return "exited"
            if p:
                return "exited"
        for sig in (signal.SIGTERM, signal.SIGKILL):
            try:
                p, _ = os.waitpid(self.pid, os.WNOHANG)
            except ChildProcessError:
                return "exited"
            if p:
                return "exited after " + str(sig)
            os.kill(self.pid, sig)
            time.sleep(2)
            self.pump(0.2)
        os.waitpid(self.pid, os.WNOHANG)
        return "killed"


ANSI = re.compile(r"\x1b\[[0-9;?<>=!]*[ -/]*[@-~]|\x1b\][^\x07\x1b]*(\x07|\x1b\\)|\x1b[P_^][^\x1b]*\x1b\\|\x1b[()][0-9A-Za-z]|\x1b[78=>]")


def strip_ansi(s):
    return ANSI.sub("", s)


def transcript_path(session_id):
    hits = glob.glob(os.path.expanduser(f"~/.claude/projects/*/{session_id}.jsonl"))
    return hits[0] if hits else None


def turn_finished(session_id, after_ts):
    p = transcript_path(session_id)
    if not p:
        return False
    tools, done = 0, False
    for line in open(p, encoding="utf-8"):
        try:
            ev = json.loads(line)
        except ValueError:
            continue
        if ev.get("type") != "assistant":
            continue
        msg = ev.get("message", {})
        kinds = [c.get("type") for c in msg.get("content", []) if isinstance(c, dict)]
        tools += kinds.count("tool_use")
        if msg.get("stop_reason") == "end_turn" and "tool_use" not in kinds:
            done = True
        elif "tool_use" in kinds:
            done = False
    return done and tools > 0


def scrub(text, scratch):
    home = os.path.expanduser("~")
    real = os.path.realpath(scratch)
    for p in sorted({real, scratch, "/private" + scratch if not scratch.startswith("/private") else scratch}, key=len, reverse=True):
        text = text.replace(p + "/", "").replace(p, ".")
    text = text.replace(home, "~")
    return text


PRIVACY = [
    r"[A-Za-z0-9._%+-]+@[A-Za-z0-9-]+\.[A-Za-z0-9.-]+",
    r"/(?:U)sers/",
    r"(?i)mikamika",
]


def privacy_hits(text, extra):
    hits = []
    for rx in PRIVACY + [re.escape(x) for x in extra]:
        for m in re.finditer(rx, text):
            hits.append({"pattern": rx, "context": text[max(0, m.start() - 30): m.start()] + "<hit>" + text[m.end(): m.end() + 30]})
    return hits


def result_text(r):
    if isinstance(r, str):
        return r
    parts = []
    for x in r or []:
        parts.append(x.get("text", "") if x.get("type") == "text" else "[" + str(x.get("type")) + "]")
    return "\n".join(parts)


def clean_transcript(path):
    rows = []
    for line in open(path, encoding="utf-8"):
        try:
            ev = json.loads(line)
        except ValueError:
            continue
        if ev.get("type") not in ("user", "assistant") or ev.get("isMeta") or ev.get("isSidechain"):
            continue
        msg = ev.get("message", {})
        content = msg.get("content")
        if isinstance(content, str):
            content = [{"type": "text", "text": content}]
        items = []
        for c in content or []:
            k = c.get("type")
            if k == "text" and c.get("text", "").strip():
                items.append({"type": "text", "text": c["text"]})
            elif k == "tool_use":
                items.append({"type": "tool_use", "name": c.get("name"), "input": c.get("input")})
            elif k == "tool_result":
                items.append({"type": "tool_result", "is_error": bool(c.get("is_error")), "text": result_text(c.get("content"))})
        if not items:
            continue
        row = {"time": ev.get("timestamp"), "role": ev["type"], "content": items}
        if ev["type"] == "assistant" and msg.get("model"):
            row["model"] = msg["model"]
        rows.append(row)
    return rows


def transcript_md(rows, prompt):
    out = ["# Claude Code session, conversation only", ""]
    n = 0
    for r in rows:
        for c in r["content"]:
            if c["type"] == "text":
                out.append(("**user:** " if r["role"] == "user" else "**assistant:** ") + c["text"].strip())
                out.append("")
            elif c["type"] == "tool_use":
                n += 1
                out.append(f"### tool call {n}: `{c['name']}`")
                out.append("```")
                out.append(json.dumps(c["input"], ensure_ascii=False))
                out.append("```")
                out.append("")
            elif c["type"] == "tool_result":
                out.append("result" + (" (isError)" if c["is_error"] else "") + ":")
                out.append("```")
                out.append(c["text"])
                out.append("```")
                out.append("")
    models = sorted({r["model"] for r in rows if r.get("model")})
    out.insert(1, "")
    out.insert(2, f"model: {', '.join(models)}; tool calls: {n}")
    return "\n".join(out) + "\n"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--prompt-file", required=True)
    ap.add_argument("--level", action="append", default=[], help="SRC[:NAME] copied into the scratch folder")
    ap.add_argument("--out", required=True)
    ap.add_argument("--scratch", default="/tmp/ledge-hero-take")
    ap.add_argument("--mcp-command", default=None)
    ap.add_argument("--mcp-args", default='["mcp"]')
    ap.add_argument("--cols", type=int, default=70)
    ap.add_argument("--rows", type=int, default=20)
    ap.add_argument("--model", default="opus")
    ap.add_argument("--cps", type=float, default=14.0)
    ap.add_argument("--seed", type=int, default=7)
    ap.add_argument("--max-turn-s", type=float, default=300)
    ap.add_argument("--private-word", action="append", default=[])
    ap.add_argument("--keep-session", action="store_true")
    ap.add_argument("--permission-mode", default="manual")
    ap.add_argument("--verbose", type=int, default=1)
    ap.add_argument("--remote", default=None, help="JSON list of ssh arguments ending with user@host; the MCP server then runs there")
    ap.add_argument("--remote-dir", default="/work/ledge-hero/scene")
    ap.add_argument("--remote-ledge", default="/work/ledge-hero/repo/target/release/ledge")
    a = ap.parse_args()

    out = os.path.abspath(a.out)
    os.makedirs(out, exist_ok=True)
    prompt = open(a.prompt_file, encoding="utf-8").read().strip()
    scratch = a.scratch
    shutil.rmtree(scratch, ignore_errors=True)
    os.makedirs(scratch)
    for spec in a.level:
        src, _, name = spec.partition(":")
        shutil.copy(src, os.path.join(scratch, name or os.path.basename(src)))
    mcp_cmd = a.mcp_command or os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", "target", "release", "ledge"))
    mcp_args = json.loads(a.mcp_args)
    ssh = None
    if a.remote:
        ssh = ["ssh", "-o", "BatchMode=yes"] + json.loads(a.remote)
        rd = a.remote_dir
        subprocess.run(ssh + [f"rm -rf {rd} && mkdir -p {rd}"], check=True, capture_output=True)
        for name in os.listdir(scratch):
            with open(os.path.join(scratch, name), "rb") as fh:
                subprocess.run(ssh + [f"cat > {rd}/{name}"], stdin=fh, check=True, capture_output=True)
        mcp_cmd, mcp_args = "ssh", ssh[1:] + [f"cd {rd} && exec {a.remote_ledge} {' '.join(mcp_args)}"]
    mcp_file = scratch.rstrip("/") + ".mcp.json"
    json.dump({"mcpServers": {"ledge": {"command": mcp_cmd, "args": mcp_args}}}, open(mcp_file, "w"))
    session_id = str(uuid.uuid4())
    args = [
        CLAUDE,
        "--model", a.model,
        "--session-id", session_id,
        "--strict-mcp-config", "--mcp-config", mcp_file,
        "--setting-sources", "project",
        "--settings", json.dumps({"theme": "dark", "spinnerTipsEnabled": False}),
        "--tools", "",
        "--allowedTools", "mcp__ledge",
        "--permission-mode", a.permission_mode,
    ] + (["--verbose"] if a.verbose else [])
    rng = random.Random(a.seed)
    s = Session(args, scratch, build_env(a.cols, a.rows), a.cols, a.rows)
    s.pump(2.0)
    if re.search(r"Trust\s*this\s*folder", strip_ansi(s.tail)):
        s.send("\x1b[B")
        s.pump(0.6)
        s.send("\r")
        s.pump(2.0)
    s.wait_for(r"/effort|shift\+tab|for\s*shortcuts", 30)
    s.wait_quiet(1.5, 10)
    s.marker("ready")
    s.pump(0.8)
    s.marker("typing")
    s.type_text(prompt, rng, a.cps)
    s.pump(0.7)
    s.send("\r")
    s.marker("submitted")
    t_sub = time.time()
    while time.time() - t_sub < a.max_turn_s and s.alive:
        s.pump(0.5)
        if turn_finished(session_id, t_sub):
            break
    s.wait_quiet(2.0, 15)
    s.marker("done")
    s.pump(2.5)
    s.marker("exit")
    s.type_text("/exit", rng, a.cps)
    s.pump(0.4)
    s.send("\r")
    how = s.stop(15)
    header = {
        "version": 2,
        "width": a.cols,
        "height": a.rows,
        "timestamp": int(s.t0),
        "title": "Claude Code + ledge MCP",
        "env": {"TERM": "xterm-256color", "SHELL": "/bin/zsh"},
    }
    events = [[t, k, scrub(d, scratch) if k != "i" else d] for t, k, d in s.events]
    with open(os.path.join(out, "session.cast"), "w", encoding="utf-8") as f:
        f.write(json.dumps(header) + "\n")
        for e in events:
            f.write(json.dumps(e, ensure_ascii=False) + "\n")
    tp = transcript_path(session_id)
    transcript = ""
    if tp:
        rows = clean_transcript(tp)
        transcript = scrub("\n".join(json.dumps(r, ensure_ascii=False) for r in rows) + "\n", scratch)
        open(os.path.join(out, "transcript.jsonl"), "w", encoding="utf-8").write(transcript)
        md = scrub(transcript_md(rows, prompt), scratch)
        open(os.path.join(out, "transcript.md"), "w", encoding="utf-8").write(md)
        transcript += md
    shutil.copy(a.prompt_file, os.path.join(out, "prompt.txt"))
    for sub, names in (("before", [x.partition(":")[2] or os.path.basename(x.partition(":")[0]) for x in a.level]),):
        os.makedirs(os.path.join(out, sub), exist_ok=True)
        for spec in a.level:
            src, _, name = spec.partition(":")
            shutil.copy(src, os.path.join(out, sub, name or os.path.basename(src)))
    os.makedirs(os.path.join(out, "after"), exist_ok=True)
    if ssh:
        tar = subprocess.run(ssh + [f"cd {a.remote_dir} && tar cf - ."], check=True, capture_output=True).stdout
        subprocess.run(["tar", "xf", "-", "-C", scratch], input=tar, check=True)
    for name in os.listdir(scratch):
        if os.path.isfile(os.path.join(scratch, name)):
            shutil.copy(os.path.join(scratch, name), os.path.join(out, "after", name))
    run = {
        "claude_version": subprocess.run([CLAUDE, "--version"], capture_output=True, text=True).stdout.strip(),
        "model_flag": a.model,
        "terminal": f"{a.cols}x{a.rows}",
        "typing_cps": a.cps,
        "seed": a.seed,
        "flags": [x if x != mcp_file else "<mcp.json>" for x in args[1:] if x != session_id],
        "env": QUIET_ENV,
        "mcp_server": {"runs_on": "linux box over ssh" if ssh else "this machine", "command": os.path.basename(a.remote_ledge if ssh else mcp_cmd), "args": json.loads(a.mcp_args), "cwd": "scene folder holding the level files"},
        "levels": [os.path.basename(x.partition(":")[2] or x.partition(":")[0]) for x in a.level],
        "markers": {d: t for t, k, d in s.events if k == "m"},
        "stop": how,
        "recorded_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(s.t0)),
    }
    json.dump(run, open(os.path.join(out, "run.json"), "w"), indent=1)
    castText = open(os.path.join(out, "session.cast"), encoding="utf-8").read()
    hits = privacy_hits(castText + transcript + json.dumps(run), a.private_word)
    json.dump(hits, open(os.path.join(out, "privacy-check.json"), "w"), indent=1, ensure_ascii=False)
    if not a.keep_session and tp:
        os.remove(tp)
        d = os.path.dirname(tp)
        if not os.listdir(d):
            os.rmdir(d)
    os.remove(mcp_file)
    print(json.dumps({"out": out, "events": len(events), "duration": events[-1][0] if events else 0, "privacy_hits": len(hits), "stop": how}))


if __name__ == "__main__":
    main()
