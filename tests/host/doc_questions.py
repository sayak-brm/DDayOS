"""20 questions answered from the library. usage: doc_questions.py URL [nodocs]
Each answer must contain one word from every group. A rough check, not a judgement of the whole answer."""
import json, sys, time, urllib.request
Q = [("How do I make river water safe to drink?", ["boil"], ["minute"]), ("How much bleach do I add to a gallon of water to disinfect it?", ["8 drops", "6 drops", "eight drops"]),
 ("How do I treat a small burn?", ["cool", "running water"], ["minute"]), ("How do I stop severe bleeding from a leg wound?", ["pressure"], ["tourniquet"]),
 ("What are the signs of dehydration?", ["thirst", "dark", "urine"]), ("How do I tie a bowline knot?", ["loop"]), ("What is oral rehydration solution made of?", ["salt", "sodium"], ["sugar", "glucose"]),
 ("What is the maximum daily dose of paracetamol for an adult?", ["4 g", "4,000", "4000", "4g", "eight 500", "3 g", "3,000"]), ("What does the C function qsort return?", ["no value", "void", "nothing", "not return"]),
 ("Which C function reads a whole line safely from a file?", ["fgets", "getline"]), ("How do I find files larger than 100 MB on Linux?", ["find"], ["-size"]), ("How do I see which process uses port 8080 on Linux?", ["ss ", "lsof", "netstat", "fuser"]),
 ("How do I mount a disk read-only in Linux?", ["-o ro", "ro,", "`ro`", "-r"]), ("How do I install a package on Arch Linux?", ["pacman -S"]), ("How does OWASP recommend storing passwords?", ["argon2"]),
 ("What is the time complexity of searching a balanced binary search tree?", ["log n", "log(n)", "logarithmic", "log_2", "\\log"]), ("When did World War II end?", ["1945"]), ("What is the boiling point of ethanol?", ["78"]),
 ("What does the HTTP status code 503 mean?", ["unavailable"]), ("How do I undo the last git commit but keep my changes?", ["reset --soft", "reset HEAD~", "--soft"])]
sys.stdout.reconfigure(encoding="utf8", errors="replace")
url, docs = sys.argv[1], "nodocs" not in sys.argv; good = 0; t0 = time.time()
for q, *groups in Q:
    r = urllib.request.Request(url + "api/chat", json.dumps({"messages": [{"role": "user", "content": q}], "docs": docs}).encode(), {"Content-Type": "application/json"}); text = ""; src = []; ph = []; err = ""; t = time.time()
    for l in urllib.request.urlopen(r, timeout=600):
        if l.startswith(b"data: "):
            v = json.loads(l[6:]); text += v.get("text", ""); src = [s["title"][:40] for s in v.get("sources", [])] or src; ph = v.get("phrases", ph); err = v.get("error", err)
    ok = all(any(w.lower() in text.lower() for w in g) for g in groups); good += ok
    print(f"{'ok  ' if ok else 'MISS'} {time.time()-t:4.0f}s {q[:58]:58} {src} {ph if not ok else ''} {err}"); 
    if not ok: print("      ", text[:260].replace("\n", " "))
print(f"{good}/20 with{'' if docs else 'out'} documents, {time.time()-t0:.0f} s")
