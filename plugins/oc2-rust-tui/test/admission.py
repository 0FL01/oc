#!/usr/bin/env python3
r"""Exercise draft ownership while the fixture holds a real stock prompt ACK.

Run on non-root Linux with bwrap user/PID/network namespaces, iproute2, Python
3.11+, and an explicitly set, owned TMPDIR outside the checkout. From the repo:

    rustc --edition=2024 plugins/oc2-rust-tui/test/fixture/screen.rs -o "$TMPDIR/admission-screen"
    python3 -I plugins/oc2-rust-tui/test/admission.py \
      --opencode "$HOME/.opencode/bin/opencode" --oc2 target/release/oc2 \
      --bun "$HOME/.bun/bin/bun" --screen "$TMPDIR/admission-screen" \
      --cache "$HOME/.bun/install/cache"

Supply stock OpenCode 2.4.2, the built Rust child, Bun (tested with 1.3.6),
and the existing screen decoder executable. The Promise client and SDK sources
come from .local/opencode (baseline eeeeaa0db3c18567bccbd2fca68b9cc6fe6227ee).
CACHE_PACKAGES lists the fixture's read-only cache entries (each with the
@@@1 suffix). These are separate from bun.lock, which locks Effect 4.1.0 and
Solid 1.9.17. The test uses the real plugin in a fixture terminal host and
serves synthetic SSE on private loopback. Logs, PTY captures and HTTP history
stay in the run directory.
"""
import argparse
from base64 import b64encode
from collections import Counter
import fcntl
import hashlib
import http.server
import json
import os
from pathlib import Path
import pty
import select
import socket
import struct
import subprocess
import sys
import tempfile
import termios
import threading
import time
from urllib.parse import urlencode
from urllib.request import Request, urlopen


FIRST = "c1-first-only-42"
PASTE = "  c1-second-43\t"
KEYS = "tail-typed-43  "
SECOND = PASTE + KEYS
PREFIX = "C1 first response streamed"
FIRST_ANSWER = PREFIX + " and finished."
SECOND_ANSWER = "C1 second response finished."
PATH = "/opt:/usr/bin:/bin"
ROOT = Path("/work")
CACHE_PACKAGES = (
    "effect@4.0.5", "solid-js@1.9.13", "fast-check@4.9.0", "pure-rand@8.4.2",
    "seroval@1.5.4", "seroval-plugins@1.5.4", "csstype@3.2.3", "find-my-way-ts@0.1.6",
    "multipasta@0.2.8", "msgpackr@2.0.5", "toml@4.3.0",
)


def launch():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    for name in ("opencode", "oc2", "bun", "screen", "cache"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    args = parser.parse_args()
    script = Path(__file__).resolve()
    repo = script.parents[3]
    if os.getuid() == 0:
        parser.error("run as a non-root user")
    if not os.environ.get("TMPDIR"):
        parser.error("set TMPDIR to an existing owned directory outside the checkout")
    scratch = Path(os.environ["TMPDIR"]).resolve()
    if (not scratch.is_dir() or scratch.is_relative_to(repo)
            or scratch.stat().st_uid != os.getuid() or scratch.stat().st_mode & 0o022):
        parser.error("TMPDIR must be owned by the caller, outside the checkout, and not writable by others")
    bindings = {f"/opt/{name}": getattr(args, name) for name in ("opencode", "oc2", "bun", "screen")}
    bindings.update({
        "/opt/admission.py": script,
        "/opt/admission-host.ts": script.parent / "fixture/admission-host.ts",
        "/opt/package/src": script.parents[1] / "src",
    })
    for spec in CACHE_PACKAGES:
        bindings[f"/opt/node_modules/{spec.split('@')[0]}"] = args.cache / f"{spec}@@@1"
    for name in ("client", "plugin", "protocol", "schema"):
        for item in ("src", "package.json"):
            bindings[f"/opt/node_modules/@opencode/{name}/{item}"] = repo / ".local/opencode/packages" / name / item
    bindings = {target: source.resolve(strict=True) for target, source in bindings.items()}

    output = Path(tempfile.mkdtemp(prefix="oc2-admission-", dir=scratch))
    print(f"artifacts: {output}", flush=True)
    child = bindings["/opt/oc2"]
    with child.open("rb") as binary:
        print(f"oc2: {child} (SHA-256 {hashlib.file_digest(binary, 'sha256').hexdigest()})", flush=True)
    command = [
        "/usr/bin/bwrap", "--unshare-user", "--unshare-pid", "--unshare-net", "--die-with-parent",
        "--uid", str(os.getuid()), "--gid", str(os.getgid()), "--cap-drop", "ALL",
        "--ro-bind", "/usr", "/usr", "--symlink", "usr/bin", "/bin",
        "--symlink", "usr/lib", "/lib", "--symlink", "usr/lib64", "/lib64",
        "--dev", "/dev", "--proc", "/proc", "--tmpfs", "/tmp", "--bind", str(output), str(ROOT),
        "--clearenv", "--setenv", "PATH", PATH,
    ]
    for target, source in bindings.items():
        command += ["--ro-bind", str(source), target]
    command += ["--chdir", str(ROOT), "--", "/usr/bin/python3", "-I", "/opt/admission.py", "--inner"]
    return subprocess.call(command, env={"PATH": "/usr/bin:/bin"}, timeout=65)


def check_isolation():
    assert os.getuid() != 0 and not Path("/home").exists() and not Path("/run").exists()
    assert socket.if_nameindex() == [(1, "lo")]
    links = subprocess.check_output(["ip", "-o", "link"], text=True).splitlines()
    assert len(links) == 1 and "LOOPBACK,UP" in links[0], links
    for family in ("-4", "-6"):
        routes = subprocess.check_output(["ip", family, "route", "show", "table", "all"], text=True).splitlines()
        for route in routes:
            assert route.split()[0] in ("local", "broadcast") and " dev lo " in route and " table local " in route, route
    for line in Path("/proc/self/status").read_text().splitlines():
        if line.startswith(("CapEff:", "CapPrm:", "CapAmb:")):
            assert int(line.split()[1], 16) == 0, line


def until(predicate, label, seconds=10, pump=lambda: time.sleep(0.03)):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        if value := predicate():
            return value
        pump()
    raise AssertionError(f"timeout: {label}")


def screen_regions(frame):
    rows = frame.splitlines()
    for index, row in enumerate(rows):
        if "╹▀▀" in row and index >= 4:
            composer = "\n".join(rows[index - 4:index - 1])
            # The decoder trims trailing whitespace and may omit the tab.
            return "".join(composer.replace("┃", "").split()), "\n".join(rows[:index - 4])
    return None, ""


class Terminal:
    def __init__(self, env, url, name, session=""):
        self.name = name
        self.log = ROOT / f"{name}.jsonl"
        self.capture = bytearray()
        self.master, self.slave = pty.openpty()
        self.original = termios.tcgetattr(self.slave)
        fcntl.ioctl(self.slave, termios.TIOCSWINSZ, struct.pack("HHHH", 40, 140, 0, 0))
        self.process = subprocess.Popen(
            [sys.executable, "-I", __file__, "--tty-exec", "/opt/bun", "run", "--no-install",
             "/opt/admission-host.ts", url, str(self.log), session],
            cwd=ROOT / "project", env=env, stdin=self.slave, stdout=self.slave, stderr=self.slave,
            start_new_session=True,
        )

    def __enter__(self):
        return self

    def __exit__(self, *_):
        try:
            self.stop()
            while select.select([self.master], [], [], 0)[0]:
                self.pump()
        finally:
            (ROOT / f"{self.name}.vt").write_bytes(self.capture)
            os.close(self.master)
            os.close(self.slave)

    def send(self, data):
        assert os.write(self.master, data) == len(data)

    def pump(self):
        if select.select([self.master], [], [], 0.03)[0]:
            tail = self.capture[-3:]
            chunk = os.read(self.master, 65536)
            self.capture.extend(chunk)
            assert len(self.capture) <= 4 * 1024 * 1024, "PTY capture limit"
            if b"\x1b[6n" in tail + chunk:
                self.send(b"\x1b[1;1R")

    def events(self):
        if not self.log.exists():
            return []
        return [json.loads(line) for line in self.log.read_text().split("\n")[:-1]]

    def expect(self, label, matches):
        def checkpoint():
            assert self.process.poll() is None, f"host exited at {label}: {self.process.returncode}"
            frame = subprocess.check_output(["/opt/screen"], input=self.capture, timeout=2).decode()
            return frame if matches(frame) else None

        frame = until(checkpoint, label, pump=self.pump)
        (ROOT / f"{self.name}.{label}.txt").write_text(frame)
        return frame

    def settle_gets(self):
        # Drain event-driven reads while the ACK is still held so a subsequent
        # session GET can witness that the child handled receipt of the ACK.
        previous = []
        quiet_since = time.monotonic()

        def quiet():
            nonlocal quiet_since, previous
            current = self.events()
            if current != previous:
                previous, quiet_since = current, time.monotonic()
            if time.monotonic() - quiet_since < 0.20:
                return False
            started, answered = (
                Counter(e["path"] for e in current if e.get("method") == "GET" and e["type"] == kind)
                for kind in ("http-start", "http")
            )
            return started == answered

        until(quiet, "event-driven reads settled", seconds=3, pump=self.pump)

    def stop(self):
        if self.process.poll() is None:
            self.process.terminate()
            try:
                until(lambda: self.process.poll() is not None, "host shutdown", seconds=5, pump=self.pump)
            finally:
                if self.process.poll() is None:
                    self.process.kill()
                    self.process.wait(timeout=2)

    def finish(self, session=None):
        self.stop()
        assert self.process.returncode == 0 and termios.tcgetattr(self.slave) == self.original
        events = self.events()
        assert not any(e["type"] == "toast" for e in events), events
        lifecycle = [e for e in events if e["type"] in ("suspend", "navigate", "resume", "shutdown", "released")]
        expected = (["suspend", "navigate", "resume", "shutdown", "released"] if session else
                    ["suspend", "shutdown", "resume", "released"])
        assert [e["type"] for e in lifecycle] == expected, lifecycle
        shutdown = next(e for e in lifecycle if e["type"] == "shutdown")
        assert shutdown["hooks"] == 1 and shutdown["children"] == ([] if session else [lifecycle[0]["pid"]]), lifecycle
        if session:
            assert lifecycle[1]["route"] == {"type": "session", "sessionID": session}, lifecycle
        assert sum(e["type"] == "http" and e.get("path") == "/api/event" and e["status"] == 200 for e in events) == 1
        return events


def run_admission(env, url, get, release_provider, prompts, provider_errors):
    def sessions():
        return [session["id"] for session in get("/api/session")["data"]]

    with Terminal(env, url, "submit") as tty:
        tty.expect("home", lambda frame: "Fixture Probe Chat" in frame)
        tty.send(FIRST.encode())
        tty.expect("first-draft", lambda frame: screen_regions(frame)[0] == FIRST)
        assert not prompts and sessions() == []
        tty.send(b"\r")

        def event(kind):
            return next((e for e in tty.events() if e["type"] == kind), None)

        held = until(lambda: event("ack-held"), "stock ACK withheld", pump=tty.pump)
        tty.expect("provider-barrier", lambda frame: PREFIX in screen_regions(frame)[1] and FIRST_ANSWER not in frame)
        assert not release_provider.is_set() and not provider_errors
        session = held["path"].split("/")[3]
        session_path = f"/api/session/{session}"
        prompt_path = f"{session_path}/prompt"

        def active():
            return session in get("/api/session/active")["data"]

        def history():
            return get(f"{session_path}/message?limit=20&order=asc")["data"]

        def posts():
            return [e["path"] for e in tty.events() if e["type"] == "http-start" and e["method"] == "POST"]

        def prove_admissions(ids):
            assert sessions() == [session]
            attempted = posts()
            assert attempted == ["/api/session"] + [prompt_path] * len(ids), attempted
            stock = [e for e in tty.events() if e.get("sessionID") == session]
            assert sum(e["event"] == "session.created" for e in stock) == 1
            for kind in ("session.inbox.enqueued", "session.inbox.delivered"):
                assert [e["inboxID"] for e in stock if e["event"] == kind] == ids, stock

        assert active(), "stock must be active during the provider barrier"
        first_id = held["id"]
        prove_admissions([first_id])
        tty.send(b"\x1b[200~" + PASTE.encode() + b"\x1b[201~")
        tty.send(KEYS.encode())

        def intact_second_draft(frame):
            composer, transcript = screen_regions(frame)
            return composer == "".join(SECOND.split()) and transcript.count(FIRST) == 1

        tty.expect("draft-while-held", intact_second_draft)
        tty.send(b"\r")
        tty.expect("extra-enter-blocked", lambda frame: "OpenCode admission pending" in frame)
        release_provider.set()
        tty.expect("answer-while-held", lambda frame: FIRST_ANSWER in screen_regions(frame)[1])
        until(lambda: not active(), "stock idle after the first prompt")
        initial = history()
        assert [row["type"] for row in initial] == ["user", "assistant", "idle"], initial
        assert initial[0]["id"] == first_id and initial[0]["text"] == FIRST, initial
        until(lambda: any(e.get("event") == "session.execution.succeeded" and e["sessionID"] == session
                          for e in tty.events()), "first completion on shared SSE", pump=tty.pump)
        tty.settle_gets()
        prove_admissions([first_id])
        assert event("ack-released") is None and prompts == [FIRST] and not provider_errors

        tty.log.with_suffix(".release-ack").touch()
        released = until(lambda: event("ack-released"), "stock ACK released", pump=tty.pump)
        assert released["id"] == first_id

        def refreshed_after_ack():
            events = tty.events()
            return any(e["type"] == "http-start" and e.get("method") == "GET" and e["path"] == session_path
                       for e in events[events.index(released) + 1:])

        until(refreshed_after_ack, "child refresh after ACK", pump=tty.pump)
        tty.expect("draft-after-ack", intact_second_draft)
        assert posts() == ["/api/session", prompt_path] and history() == initial
        tty.send(b"\r")

        def both_answers(frame):
            composer, transcript = screen_regions(frame)
            markers = (FIRST, FIRST_ANSWER, PASTE.strip(), KEYS.strip(), SECOND_ANSWER)
            return composer == "" and all(transcript.count(marker) == 1 for marker in markers)

        tty.expect("both-answers", both_answers)
        until(lambda: not active(), "stock idle after the second prompt")
        saved = history()
        (ROOT / "history.json").write_text(json.dumps(saved, indent=2) + "\n")
        assert saved[:3] == initial and [row["type"] for row in saved[3:]] == ["user", "assistant", "idle"], saved
        assert saved[3]["text"] == SECOND, repr(saved[3]["text"])
        ids = [first_id, saved[3]["id"]]
        assert len(set(ids)) == 2
        prove_admissions(ids)
        for index, answer in ((1, FIRST_ANSWER), (4, SECOND_ANSWER)):
            assistant = saved[index]
            assert assistant["time"].get("completed") and not assistant.get("error") and assistant["cost"] == 0, assistant
            assert [part["text"] for part in assistant["content"] if part["type"] == "text"] == [answer]
            assert saved[index + 1]["outcome"] == "succeeded"
        assert prompts == [FIRST, SECOND] and not provider_errors, (prompts, provider_errors)
        tty.send(b"/exit\r")
        tty.expect("host-resumed", lambda frame: "Fixture host resumed." in frame)
        events = tty.finish(session)
        assert [e["id"] for e in events if e["type"] == "ack-released"] == ids
        assert [e["status"] for e in events if e["type"] == "http" and e.get("method") == "POST"] == [200, 200, 200]
        prove_admissions(ids)

    with Terminal(env, url, "reopen", session) as tty:
        tty.expect("saved-history", both_answers)
        assert all(e.get("method") != "POST" for e in tty.finish())
    assert history() == saved and sessions() == [session]
    assert prompts == [FIRST, SECOND] and not provider_errors, (prompts, provider_errors)


def inner():
    check_isolation()
    prompts, provider_errors = [], []
    release_provider = threading.Event()

    class Provider(http.server.BaseHTTPRequestHandler):
        def log_message(self, *_):
            pass

        def do_POST(self):
            try:
                assert self.path == "/v1/chat/completions", self.path
                size = int(self.headers["Content-Length"])
                assert 0 < size <= 1024 * 1024
                body = json.loads(self.rfile.read(size))
                assert body["model"] == "probe-chat" and body["stream"] is True
                last = [message["content"] for message in body["messages"] if message["role"] == "user"][-1]
                text = last if isinstance(last, str) else "".join(part["text"] for part in last if part["type"] == "text")
                prompts.append(text)
                assert text in (FIRST, SECOND), repr(text)
                self.send_response(200)
                self.send_header("Content-Type", "text/event-stream")
                self.end_headers()

                def emit(delta, finish=None):
                    chunk = {"id": "chatcmpl_fixture", "model": body["model"], "object": "chat.completion.chunk",
                             "choices": [{"index": 0, "delta": delta, "finish_reason": finish}], "usage": None}
                    self.wfile.write(("data: " + json.dumps(chunk) + "\n\n").encode())
                    self.wfile.flush()

                emit({"role": "assistant"})
                if text == FIRST:
                    emit({"content": PREFIX})
                    assert release_provider.wait(14), "provider barrier was not released"
                    emit({"content": FIRST_ANSWER[len(PREFIX):]})
                else:
                    emit({"content": SECOND_ANSWER})
                emit({}, "stop")
                self.wfile.write(b"data: [DONE]\n\n")
                self.wfile.flush()
            except Exception as error:
                provider_errors.append(repr(error))

    with http.server.ThreadingHTTPServer(("127.0.0.1", 0), Provider) as provider:
        thread = threading.Thread(target=provider.serve_forever, daemon=True)
        thread.start()
        try:
            run_stock(provider.server_port, release_provider, prompts, provider_errors)
        finally:
            release_provider.set()
            provider.shutdown()
            thread.join()
            (ROOT / "provider.json").write_text(json.dumps({"prompts": prompts, "errors": provider_errors}) + "\n")


def run_stock(provider_port, release_provider, prompts, provider_errors):
    env = {"PATH": PATH, "HOME": str(ROOT / "home"), "TERM": "xterm-256color", "LANG": "C.UTF-8", "TMPDIR": "/tmp",
           "OPENCODE_DISABLE_MODELS_FETCH": "true", "OPENCODE_DISABLE_AUTOUPDATE": "true", "OPENCODE_DISABLE_FREE_MODELS": "true",
           "OPENCODE_PASSWORD": "local-admission-fixture", "OPENCODE_CONFIG_DIR": str(ROOT / "config"),
           "XDG_RUNTIME_DIR": str(ROOT / "runtime")}
    for name in ("config", "data", "cache", "state"):
        env[f"XDG_{name.upper()}_HOME"] = str(ROOT / name)
    for name in ("project", "home", "config", "data", "cache", "state", "runtime"):
        (ROOT / name).mkdir(mode=0o700)
    project = ROOT / "project"
    model = {"name": "Fixture Probe Chat", "capabilities": {"tools": False, "input": ["text"], "output": ["text"]},
             "cost": {"input": 0, "output": 0}, "limit": {"context": 100000, "output": 10000}}
    (project / "opencode.json").write_text(json.dumps({
        "update": "disable", "model": "probe/probe-chat", "default_agent": "build",
        "agents": {"title": {"disabled": True}},
        "providers": {"probe": {"name": "Probe", "package": "aisdk:@ai-sdk/openai-compatible",
                                "settings": {"baseURL": f"http://127.0.0.1:{provider_port}/v1", "apiKey": "fixture-only"},
                                "models": {"probe-chat": model}}},
    }))
    with socket.socket() as port_probe:
        port_probe.bind(("127.0.0.1", 0))
        port = port_probe.getsockname()[1]
    url = f"http://127.0.0.1:{port}"
    auth = "Basic " + b64encode(f"opencode:{env['OPENCODE_PASSWORD']}".encode()).decode()

    def get(path):
        with urlopen(Request(url + path, headers={"Authorization": auth}), timeout=1) as response:
            assert response.status == 200
            return json.loads(response.read(2 * 1024 * 1024))

    with (ROOT / "stock.log").open("wb") as log:
        server = subprocess.Popen(["/opt/opencode", "serve", "--hostname", "127.0.0.1", "--port", str(port)],
                                  cwd=project, env=env, stdin=subprocess.DEVNULL, stdout=log, stderr=log)
        try:
            def ready():
                assert server.poll() is None, f"stock exited: {server.returncode}"
                try:
                    return get("/api/info")
                except OSError:
                    return None

            info = until(ready, "stock ready")
            assert info["version"] == "2.4.2", info
            query = urlencode({"location[directory]": str(project)})

            def configured():
                selected = get(f"/api/model/default?{query}")["data"]
                return selected and [selected["providerID"], selected["id"]] == ["probe", "probe-chat"]

            until(configured, "stock fixture model configured")
            run_admission(env, url, get, release_provider, prompts, provider_errors)
        finally:
            server.terminate()
            try:
                server.wait(timeout=5)
            except subprocess.TimeoutExpired:
                server.kill()
                server.wait(timeout=2)
                raise
    print("PASS: real ACK held, exact second draft admitted once and restored from stock history", flush=True)


if __name__ == "__main__":
    if not __debug__:
        sys.exit("run without Python optimization so assertions remain enabled")
    if sys.argv[1:2] == ["--tty-exec"]:
        fcntl.ioctl(0, termios.TIOCSCTTY, 0)
        os.execv(sys.argv[2], sys.argv[2:])
    if sys.argv[1:] == ["--inner"]:
        inner()
    else:
        sys.exit(launch())
