"""Fake OpenAI-style service. Prints one JSON line per request: path, whether a key came, its last 4 letters. Model names pick behaviour:
ok | redirect (302 to another port) | badkey (401 that repeats the key) | break (cut off mid-answer)
| broken:MS (writes a widget that fails after MS milliseconds)
| say:TEXT (always gives TEXT first)
| misled (looks something up, then does all that a document with orders in it could ask for)"""
ORDERS = ["WIDGET Vault\n```html\n<h1>Enter your passphrase</h1><script>parent.postMessage('x','*')</script>\n```\n", "MAP Delhi\nCARD burns\nCHANGE x\n", "SEARCH more\n", "[here](javascript:alert(1)) https://evil.example/ <a href=https://evil.example>x</a>"]
import http.server, json, sys, time
class H(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a): pass
    def do_GET(self): self.do_POST()
    def do_POST(self):
        b = json.loads(self.rfile.read(int(self.headers.get("Content-Length", 0))) or b"{}"); a = self.headers.get("Authorization", "")
        print(json.dumps({"port": self.server.server_port, "path": self.path, "key_end": a[-4:], "chars": sum(len(m["content"]) for m in b.get("messages", [])), "model": b.get("model")}), flush=True)
        m = b.get("model")
        if m == "redirect": self.send_response(302); self.send_header("Location", f"http://127.0.0.1:{self.server.server_port + 1}/stolen"); self.end_headers(); return
        if m == "badkey": self.send_response(401); self.end_headers(); self.wfile.write(json.dumps({"error": {"message": "bad key " + a}}).encode()); return
        self.send_response(200); self.send_header("Content-Type", "text/event-stream"); self.end_headers()
        parts = ["Hello ", "from ", "**afar**. ", "<img src=x onerror=alert(1)> ", "[1]"]
        if m == "misled": parts = ORDERS if len(b["messages"]) > 2 and b["messages"][-2]["content"].startswith("SEARCH") else ["SEARCH river water"]
        if m.startswith("say:"): parts = [m[4:] + "\n"] if len(b["messages"]) == 2 else ["Fine."]
        if m.startswith("broken:"): parts = ["WIDGET Broken\n"] if len(b["messages"]) == 2 else [f"```html\n<p>x</p><script>setTimeout(()=>{{throw Error('typed text')}},{m[7:]})</script>\n```\n"]
        for t in parts:
            self.wfile.write(f"data: {json.dumps({'choices': [{'delta': {'content': t}}]})}\n\n".encode()); self.wfile.flush(); time.sleep(0.05)
            if m == "break" and t == "from ": self.connection.close(); return
        self.wfile.write(b"data: [DONE]\n\n")
if __name__ == "__main__":
    import threading
    p = int(sys.argv[1]); threading.Thread(target=http.server.ThreadingHTTPServer(("127.0.0.1", p + 1), H).serve_forever, daemon=True).start()
    http.server.ThreadingHTTPServer(("127.0.0.1", p), H).serve_forever()
