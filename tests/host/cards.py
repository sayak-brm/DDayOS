"""Does each topic bring up the right emergency card? No model needed. usage: cards.py URL
First the topics a model names ("CARD bleeding"), then what people shout, answered by a model that always wants to talk."""
import http.server, json, sys, threading, urllib.request
import fake_service
url = sys.argv[1]; s = http.server.ThreadingHTTPServer(("127.0.0.1", 0), fake_service.H); threading.Thread(target=s.serve_forever, daemon=True).start(); fake_service.print = lambda *a, **k: None; bad = 0
def post(p, b): return urllib.request.urlopen(urllib.request.Request(url + p, json.dumps(b).encode(), {"Content-Type": "application/json"}), timeout=60).read().decode()
def ask(say, q):
    post("api/service", {"name": "Fake", "base": f"http://127.0.0.1:{s.server_port}/v1", "model": "say:" + say, "key": ""}); ev = [json.loads(l[6:]) for l in post("api/chat", {"service": "Fake", "docs": False, "messages": [{"role": "user", "content": q}]}).splitlines() if l.startswith("data: ")]
    return next((v["card"]["title"] for v in ev if "card" in v), None) or next((v["sources"][0]["title"] for v in ev if v.get("sources")), None)
TOPICS = {"bleeding": "Severe bleeding", "severe bleeding": "Severe bleeding", "broken bones": "Broken bones", "burns": "Burns", "chemical leak": "Chemical leak", "choking": "Choking", "carbon monoxide": "Carbon monoxide", "hypothermia": "Hypothermia", "CPR": "Not breathing", "earthquake": "Earthquake", "fire": "Fire", "flood": "Flood", "food": "Food", "heat stroke": "Heat stroke", "nuclear": "Nuclear", "rule of 3": "What first", "diarrhoea": "Diarrhoea", "shock": "Shock", "rescue signal": "Signal", "snake bite": "Snake", "water": "Make water safe"}
CRIES = {"He is not breathing": "Not breathing", "She is choking!": "Choking", "Fire!": "Fire", "The house is on fire": "Fire", "How do I stop severe bleeding from a leg wound?": "Severe bleeding", "My mother is bleeding a lot from her arm, what do I do?": "Severe bleeding", "There is an earthquake right now": "Earthquake", "I think there is carbon monoxide in here": "Carbon monoxide", "Someone was bitten by a snake": "Snake", "Thanks": None, "Write a birthday wish for my sister.": None, "Who was Ada Lovelace?": None}
for say, q, want in [("CARD " + t, "Show me that card", w) for t, w in TOPICS.items()] + [("Sure, let us talk.", q, w) for q, w in CRIES.items()]:
    got = ask(say, q); ok = got is None if want is None else (got or "").startswith(want); bad += not ok; print("PASS" if ok else "FAIL", say if say.startswith("CARD") else q, "->", got)
post("api/service/delete", {"name": "Fake"}); print(f"FAILED: {bad}" if bad else "ALL PASS"); sys.exit(bool(bad))
