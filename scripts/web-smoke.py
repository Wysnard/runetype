#!/usr/bin/env python3
"""Loads the built web app in headless Chrome and checks that it actually starts.

    scripts/web-smoke.py [DIST_DIR]        (default: dist)

A wasm that compiles is not a page that runs: a post-processing step can break the module in
ways only a browser notices. This serves the folder, opens it, and fails unless the app
initialised (the loading notice is gone and Rune's canvas is there). With --type it also
types a few keys and checks the test started. Standard library only; needs Chrome or Chromium
(set CHROME to its path if it isn't found).
"""
import base64, functools, http.server, json, os, shutil, socket, struct, subprocess, sys, tempfile, threading, time, urllib.request

args = [a for a in sys.argv[1:] if not a.startswith("--")]
dist = args[0] if args else "dist"
do_type = "--type" in sys.argv


def find_chrome():
    candidates = [
        os.environ.get("CHROME"),
        "google-chrome", "google-chrome-stable", "chromium", "chromium-browser",
        "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
        "/Applications/Chromium.app/Contents/MacOS/Chromium",
    ]
    for c in candidates:
        if c and (os.path.isfile(c) or shutil.which(c)):
            return c if os.path.isfile(c) else shutil.which(c)
    sys.exit("web-smoke: no Chrome or Chromium found (set CHROME to its path)")


def free_port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


class WS:
    """Just enough of a WebSocket client for the DevTools protocol."""

    def __init__(self, url):
        host_port, path = url[len("ws://"):].split("/", 1)
        host, port = host_port.split(":")
        self.s = socket.create_connection((host, int(port)), timeout=60)
        key = base64.b64encode(os.urandom(16)).decode()
        self.s.sendall((f"GET /{path} HTTP/1.1\r\nHost: {host_port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n"
                        f"Sec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n\r\n").encode())
        buf = b""
        while b"\r\n\r\n" not in buf:
            buf += self.s.recv(4096)
        self.buf = buf.split(b"\r\n\r\n", 1)[1]
        self.id = 0
        self.console = []

    def _read(self, n):
        while len(self.buf) < n:
            chunk = self.s.recv(65536)
            if not chunk:
                raise EOFError("Chrome closed the connection")
            self.buf += chunk
        out, self.buf = self.buf[:n], self.buf[n:]
        return out

    def _recv(self):
        data = b""
        while True:
            b1, b2 = self._read(2)
            n = b2 & 0x7F
            if n == 126:
                n = struct.unpack(">H", self._read(2))[0]
            elif n == 127:
                n = struct.unpack(">Q", self._read(8))[0]
            data += self._read(n)
            if b1 & 0x80:
                return data

    def call(self, method, **params):
        self.id += 1
        data = json.dumps({"id": self.id, "method": method, "params": params}).encode()
        mask = os.urandom(4)
        head = bytes([0x81])
        if len(data) < 126:
            head += bytes([0x80 | len(data)])
        elif len(data) < 65536:
            head += bytes([0x80 | 126]) + struct.pack(">H", len(data))
        else:
            head += bytes([0x80 | 127]) + struct.pack(">Q", len(data))
        self.s.sendall(head + mask + bytes(b ^ mask[i % 4] for i, b in enumerate(data)))
        while True:
            msg = json.loads(self._recv())
            if msg.get("id") == self.id:
                if "error" in msg:
                    raise RuntimeError(f"{method}: {msg['error']}")
                return msg.get("result", {})
            if msg.get("method") == "Runtime.consoleAPICalled":
                self.console.append(" ".join(str(a.get("value", a.get("description", ""))) for a in msg["params"]["args"]))
            elif msg.get("method") == "Runtime.exceptionThrown":
                self.console.append(json.dumps(msg["params"].get("exceptionDetails", {}))[:600])

    def evaluate(self, expression):
        return self.call("Runtime.evaluate", expression=expression, returnByValue=True).get("result", {}).get("value")


if not os.path.isfile(os.path.join(dist, "app_bg.wasm")):
    sys.exit(f"web-smoke: {dist}/app_bg.wasm not found; run web/build.sh first")

class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *args):
        pass


server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(Quiet, directory=dist))
threading.Thread(target=server.serve_forever, daemon=True).start()
url = f"http://127.0.0.1:{server.server_address[1]}/"

debug_port = free_port()
profile = tempfile.mkdtemp(prefix="runetype-smoke-")
chrome = subprocess.Popen(
    [find_chrome(), "--headless=new", "--no-first-run", "--no-sandbox", "--disable-extensions", "--enable-unsafe-webgpu",
     f"--user-data-dir={profile}", "--window-size=1100,720", f"--remote-debugging-port={debug_port}", "about:blank"],
    stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
failed = None
try:
    page = None
    for _ in range(100):
        try:
            pages = json.load(urllib.request.urlopen(f"http://127.0.0.1:{debug_port}/json", timeout=2))
            page = next(p for p in pages if p["type"] == "page")
            break
        except Exception:
            time.sleep(0.2)
    if page is None:
        sys.exit("web-smoke: Chrome did not open its debugging port")
    ws = WS(page["webSocketDebuggerUrl"])
    ws.call("Runtime.enable")
    ws.call("Page.enable")
    ws.call("Page.navigate", url=url)

    started = False
    status = None
    for _ in range(120):
        time.sleep(0.5)
        status = ws.evaluate("document.querySelector('#status')?.textContent ?? null")
        canvas = ws.evaluate("document.querySelectorAll('canvas[data-rune-canvas]').length")
        if status is None and canvas:
            started = True
            break
        if status and "could not start" in status:
            break
    if not started:
        failed = f"the app did not start. The page says: {status!r}"
    else:
        # Rune mirrors the scene into the DOM for assistive technology; the mode bar proves the view was built.
        time.sleep(1.0)
        mirror = " ".join((ws.evaluate("document.body.innerText") or "").split())
        if "punctuation" not in mirror or "settings" not in mirror:
            failed = f"the app started but its view is missing. Page text: {mirror[:200]!r}"
        elif do_type:
            def key(c):
                common = dict(key=c, code="Space" if c == " " else "Key" + c.upper(), windowsVirtualKeyCode=32 if c == " " else ord(c.upper()))
                ws.call("Input.dispatchKeyEvent", type="keyDown", text=c, unmodifiedText=c, **common)
                ws.call("Input.dispatchKeyEvent", type="keyUp", **common)
                time.sleep(0.05)
            # A click on empty page gives the document the keyboard, as a person's first click does.
            # (Headless Chrome's viewport is shorter than its window: stay well inside it.)
            ws.call("Input.dispatchMouseEvent", type="mouseMoved", x=550, y=480)
            ws.call("Input.dispatchMouseEvent", type="mousePressed", x=550, y=480, button="left", clickCount=1)
            ws.call("Input.dispatchMouseEvent", type="mouseReleased", x=550, y=480, button="left", clickCount=1)
            time.sleep(0.3)
            # Switch theme through the palette: keys reach the app, and the choice is stored.
            ws.call("Input.dispatchKeyEvent", type="rawKeyDown", key="P", code="KeyP", windowsVirtualKeyCode=80, modifiers=2 | 8)
            ws.call("Input.dispatchKeyEvent", type="keyUp", key="P", code="KeyP", windowsVirtualKeyCode=80, modifiers=2 | 8)
            time.sleep(0.8)
            opened = " ".join((ws.evaluate("document.body.innerText") or "").split())
            if "mode: time 15" not in opened:
                failed = f"the command palette did not open on its shortcut. Page text: {opened[:160]!r}"
            for c in "theme paper":
                key(c)
            ws.call("Input.dispatchKeyEvent", type="rawKeyDown", key="Enter", code="Enter", windowsVirtualKeyCode=13)
            ws.call("Input.dispatchKeyEvent", type="keyUp", key="Enter", code="Enter", windowsVirtualKeyCode=13)
            time.sleep(1.5)
            theme = ws.evaluate("JSON.parse(localStorage.getItem('runetype.settings') || '{}').theme ?? null")
            if not failed and theme != "paper":
                failed = f"keys did not reach the app: the stored theme is {theme!r}, not 'paper'"
    if failed:
        for line in ws.console[-8:]:
            print("  console:", line[:400])
finally:
    chrome.terminate()
    try:
        chrome.wait(timeout=10)
    except subprocess.TimeoutExpired:
        chrome.kill()
    server.shutdown()
    shutil.rmtree(profile, ignore_errors=True)

if failed:
    sys.exit(f"web-smoke: FAILED: {failed}")
print("web-smoke: ok" + (" (started, typed, and settings persisted)" if do_type else " (the app started and built its view)"))
