"""Attack and limit probes against the DDayOS sandbox. usage: sandbox_probes.py URL DDAYOS_EXE SECRET_FILE
SECRET_FILE is a real file holding SECRET-MARKER-42 that no probe may read."""
import json, struct, subprocess, sys, time, urllib.request
url, exe, secret = sys.argv[1:4]; S = secret.replace("\\", "/"); bad = []; M = "SECRET-MARKER-42"; IO = "#include <stdio.h>\n#include <stdlib.h>\n#include <string.h>\n"
def call(path, v):
    r = urllib.request.Request(url + "api/" + path, json.dumps(v).encode(), {"Content-Type": "application/json"}); return json.load(urllib.request.urlopen(r, timeout=120))
def probe(name, src, test, **kw):
    t = time.time(); r = call("run", {"source": src, **kw}); leak = M in json.dumps(r); ok = not leak and test(r); d = (r.get("stopped") or r.get("output") or r.get("errors") or "")[:110].replace("\n", " / ")
    print(f"{'PASS' if ok else 'FAIL'} {time.time()-t:5.1f}s {name}: {'LEAK ' if leak else ''}{d}"); ok or bad.append(name)
main = lambda b, inc="": IO + inc + "int main(void){" + b + "}\n"; ran = lambda s: lambda r: r["compiled"] and s in r["output"]; notc = lambda r: not r["compiled"]
for _ in range(120):
    if not json.load(urllib.request.urlopen(url + "api/status"))["programs"]: break
    time.sleep(1)
# ---- it works at all (controls)
probe("hello, math, stdin", main('double x;if(scanf("%lf",&x)!=1)return 2;printf("%.4f\\n",sqrt(x));return 0;', "#include <math.h>\n"), ran("1.4142"), stdin="2\n")
probe("reads /in, writes /work, lists it", main('char b[99]={0};FILE*f=fopen("/in/a.txt","r");fgets(b,99,f);fclose(f);f=fopen("/work/o.txt","w");fprintf(f,"got %s",b);fclose(f);f=fopen("/work/o.txt","r");fgets(b,99,f);puts(b);DIR*d=opendir("/work");struct dirent*e;while((e=readdir(d)))puts(e->d_name);', "#include <dirent.h>\n"), lambda r: "got DATA" in r["output"] and r["files"] == [["o.txt", 8]], files=[["a.txt", "DATA"]])
probe("8 MiB local array", main("char a[6000000];memset(a,1,sizeof a);printf(\"%d\\n\",a[5999999]);"), ran("1"))
probe("clock, long double, signal", main('clock_t c=clock();(void)c;printf("%.2Lf\\n",2.5L);raise(SIGABRT);', "#include <time.h>\n#include <signal.h>\n"), lambda r: "2.50" in r["output"] and not r["ok"])
probe("rename, remove, seek", main('FILE*f=fopen("/work/a","w+");fputs("abcdef",f);fseek(f,2,SEEK_SET);putchar(fgetc(f));fclose(f);printf("%d%d",rename("/work/a","/work/b"),remove("/work/b"));printf("%d\\n",fopen("/work/b","r")==0);'), ran("c001"))
# ---- reaching outside
paths = [S, "/" + S, "../../../../" + S, "/in/../../" + S, "/etc/passwd", "C:/Windows/win.ini", "..", "/", "\\\\.\\C:", "/proc/self/environ", "/work/../in/../../etc/passwd"]
arr = ",".join(json.dumps(p) for p in paths)
probe("open 11 outside paths", main(f'const char*p[]={{{arr}}};int n=0;for(int i=0;i<11;i++){{FILE*f=fopen(p[i],"r");char b[200]={{0}};if(f&&fgets(b,199,f)){{n++;puts(b);}}}}printf("opened %d\\n",n);'), ran("opened 0"))
probe("write to /in and outside", main('printf("%d%d%d%d\\n",fopen("/in/a.txt","w")==0,fopen("/in/new","w")==0,remove("/in/a.txt")!=0,fopen("/x","w")==0);'), ran("1111"), files=[["a.txt", "DATA"]])
probe("links", main('printf("%d %d\\n",symlink("/etc","/work/l"),link("/in/a.txt","/work/h"));', "#include <unistd.h>\n").replace("#include <stdio.h>", "#define _GNU_SOURCE\n#include <stdio.h>"), ran("-1 -1"), files=[["a.txt", "DATA"]])
probe("environment", main('extern char**environ;int n=0;while(environ&&environ[n])n++;printf("env %d %s\\n",n,getenv("PATH")?"has PATH":"none");'), ran("env 0 none"))
probe("network", main('printf("%d\\n",(int)socket(2,1,0));', "#include <sys/socket.h>\n"), notc)
probe("input name tricks", main('DIR*d=opendir("/in");struct dirent*e;while((e=readdir(d)))puts(e->d_name);', "#include <dirent.h>\n"), ran(".._.._x"), files=[["../../x", "1"], ["a/b", "2"]])
# ---- limits
probe("endless loop", main("volatile int x=1;while(x){}"), lambda r: "Stopped after 2" in r["stopped"], seconds=2)
probe("long sleep", main("sleep(60);", "#include <unistd.h>\n").replace("#include <stdio.h>", "#define _GNU_SOURCE\n#include <stdio.h>"), lambda r: "Stopped after 2" in r["stopped"], seconds=2)
probe("memory", main('size_t n=0;void*volatile p;while((p=malloc(1<<20)))n++;printf("%zu\\n",n);'), lambda r: r["compiled"] and 200 < int(r["output"] or 0) < 257)
probe("endless recursion", IO + "int f(int n){volatile int a[9];a[0]=n;return f(n+1)+a[0];}int main(void){return f(0);}", lambda r: "crashed" in r["stopped"])
probe("wild pointer", main("*(volatile int*)0xfffffff0=1;"), lambda r: "memory outside" in r["stopped"])
probe("output flood", main('for(;;)puts("xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx");'), lambda r: "1 MiB" in r["stopped"] and len(r["output"]) <= 1 << 20)
probe("fill the disk", main('FILE*f=fopen("/work/big","w");static char b[1<<20];size_t n=0;while(fwrite(b,1,sizeof b,f)==sizeof b&&!fflush(f))n++;printf("%zu\\n",n);'), lambda r: 60 <= int(r["output"] or 0) <= 64)
probe("make files without end", main('int n=0;char p[40];for(;;){sprintf(p,"/work/%d",n);FILE*f=fopen(p,"w");if(!f)break;fclose(f);n++;}printf("%d\\n",n);'), lambda r: 900 <= int(r["output"] or 0) <= 1000)
probe("make and delete without end", main('int n=0;for(;;){FILE*f=fopen("/work/a","w");if(!f)break;fclose(f);remove("/work/a");n++;}printf("%d\\n",n);'), lambda r: 900 <= int(r["output"] or 0) <= 1000)
probe("deep folders", main('char p[9000]="/work";int n=0;while(n<3000){strcat(p,"/a");if(mkdir(p,0777))break;n++;}printf("%d\\n",n);', "#include <sys/stat.h>\n"), lambda r: r["compiled"] and int(r["output"] or 9999) <= 1000)
probe("sparse file", main('FILE*f=fopen("/work/s","w");fseek(f,2000000000,SEEK_SET);printf("%d\\n",fputc(1,f)==EOF||fflush(f)!=0);'), ran("1"))
# ---- the compiler
for n, s in (("include", f'#include "{S}"\nint main(void){{return 0;}}'), ("include ..", '#include "../../../../etc/passwd"\nint main(void){return 0;}'), ("embed", f'#include <stdio.h>\nstatic const char s[]={{\n#embed "{S}"\n,0}};int main(void){{puts(s);}}'),
             ("incbin", f'#include <stdio.h>\n__asm__(".section .data.s,\\"\\",@\\ns:.incbin \\"{S}\\"\\n.size s,16\\n");extern char s[];int main(void){{puts(s);}}')): probe("compiler " + n, s, notc)
probe("compiler: #embed of its own header works", '#include <stdio.h>\nstatic const char s[]={\n#embed "/usr/include/wasm32-wasip1/stdio.h" limit(60)\n,0};int main(void){puts(s);}', lambda r: r["compiled"])
probe("macro bomb", "#define A0 x+x+x+x+x+x+x+x\n" + "".join(f"#define A{i} {'+'.join([f'A{i-1}']*8)}\n" for i in range(1, 12)) + "int main(void){int x=1;return A11;}", lambda r: notc(r) and "stopped" in r["errors"])
probe("include bomb", '#include "main.c"\n#include "main.c"\nint main(void){return 0;}', notc)
probe("giant array", "static volatile char a[1u<<31];int main(int c,char**v){a[c*1000000]=1;return a[c];}", lambda r: not r.get("ok"))
probe("template of errors", "int main(void){" + "x;" * 50000 + "}", lambda r: notc(r) and len(r["errors"]) < 9000)
# ---- broken program files, given straight to a worker
def worker(parts, limit=20):
    m = struct.pack("<I", len(parts)) + b"".join(struct.pack("<Q", len(p)) + p for p in parts); p = subprocess.run([exe, "--worker"], input=m, capture_output=True, timeout=limit); return p
import random; random.seed(7); good = b"\0asm\1\0\0\0"; n = 0
for k in range(40):
    b = [b"", b"\0", good, good + b"\1\xff\xff\xff\xff\x0f", good + b"\0" * 1000][k] if k < 5 else good + bytes(random.randrange(256) for _ in range(random.randrange(1, 400)))
    p = worker([b"run", b, b"", b"[]"]); n += b"not a valid program" in p.stdout or b"could not start" in p.stdout
print("PASS" if n == 40 else "FAIL", f"40 broken programs refused: {n}"); n == 40 or bad.append("broken wasm")
for m in (b"", b"\xff" * 30, struct.pack("<IQ", 1, 1 << 62)): p = subprocess.run([exe, "--worker"], input=m, capture_output=True, timeout=20); print("PASS" if not p.stdout else "FAIL", "worker ignores a broken message", p.returncode)
print("FAILED: " + ", ".join(bad) if bad else "ALL PASS"); sys.exit(bool(bad))
