"""30 fixed C11 tasks. Each: id, prompt, Python reference (stdin text -> stdout text), inputs."""
import math, re
from collections import Counter, OrderedDict
T = []
def task(id, prompt, *inputs):
    def deco(f): T.append((id, prompt, f, inputs)); return f
    return deco
ints = lambda s: list(map(int, s.split()))

@task("sum", "Read integers from stdin until end of input. Print their sum.", "1 2 3\n", "", "-5 10\n2000000000 2000000000\n")
def _(s): return str(sum(ints(s)))
@task("fizz", "Read n. For i from 1 to n print one line: FizzBuzz if i is divisible by 15, Fizz if by 3, Buzz if by 5, else i.", "15", "1")
def _(s): return "\n".join("Fizz"*(i%3==0)+"Buzz"*(i%5==0) or str(i) for i in range(1, int(s)+1))
@task("wc", "Read all of stdin. Print three numbers separated by spaces: number of newline characters, number of words (separated by whitespace), number of bytes.", "a b\nc\n", "", "  x  \n\n y")
def _(s): return f"{s.count(chr(10))} {len(s.split())} {len(s)}"
@task("primes", "Read n. Print all primes up to and including n on one line separated by single spaces. If there are none print none.", "30", "1", "2", "100")
def _(s):
    p = [i for i in range(2, int(s)+1) if all(i % j for j in range(2, math.isqrt(i)+1))]; return " ".join(map(str, p)) or "none"
@task("revline", "Read one line (up to 1000 characters). Print it reversed, without the newline character being part of the reversal.", "hello world\n", "a\n", "x" * 900 + "y\n")
def _(s): return s.rstrip("\n")[::-1]
@task("gcd", "Read two positive integers up to 1000000000000. Print their greatest common divisor and least common multiple separated by a space. The result fits in 64 bits.", "12 18", "1000000007 3", "600000000000 400000000000")
def _(s): a, b = ints(s); return f"{math.gcd(a, b)} {a // math.gcd(a, b) * b}"
@task("sortu", "Read n, then n integers. Print the distinct values in ascending order, one per line.", "5 3 1 3 2 1", "1 -7", "6 5 4 3 2 1 0")
def _(s): return "\n".join(map(str, sorted(set(ints(s)[1:]))))
@task("binsearch", "Read n, then n integers in ascending order, then q, then q integers. For each of the q values print the index (from 0) of its first occurrence, or -1.", "5 1 3 3 5 9 3 3 4 9", "0 1 5")
def _(s): v = ints(s); n = v[0]; a = v[1:n+1]; return "\n".join(str(a.index(x) if x in a else -1) for x in v[n+2:])
@task("wordfreq", "Read text from stdin. Words are runs of letters a-z or A-Z, compared without regard to case. Print each word in lower case with its count as 'word count', ordered by count from high to low, then alphabetically.", "The cat. the dog!\nA cat", "it's It's")
def _(s): return "\n".join(f"{w} {c}" for w, c in sorted(Counter(re.findall("[a-z]+", s.lower())).items(), key=lambda x: (-x[1], x[0])))
@task("matmul", "Read n, then two n by n integer matrices row by row. Print their product, one row per line, values separated by single spaces.", "2 1 2 3 4 5 6 7 8", "1 3 4")
def _(s):
    v = ints(s); n = v[0]; a = v[1:1+n*n]; b = v[1+n*n:]
    return "\n".join(" ".join(str(sum(a[i*n+k]*b[k*n+j] for k in range(n))) for j in range(n)) for i in range(n))
@task("rpn", "Read one line with an integer expression in reverse Polish notation, tokens separated by spaces, operators + - * / (division truncates toward zero). Print the result, or 'error' on division by zero or a malformed expression.", "3 4 + 2 *\n", "7 -2 /\n", "1 0 /\n", "1 +\n", "1 2\n")
def _(s):
    st = []
    for t in s.split():
        if t in "+-*/":
            if len(st) < 2: return "error"
            b, a = st.pop(), st.pop()
            if t == "/" and b == 0: return "error"
            st.append(a+b if t == "+" else a-b if t == "-" else a*b if t == "*" else int(a/b))
        else: st.append(int(t))
    return str(st[0]) if len(st) == 1 else "error"
@task("infix", "Read one line with an integer arithmetic expression using + - * / parentheses and optional spaces, with normal precedence (division truncates toward zero, no unary minus). Print its value.", "1 + 2 * 3\n", "(1+2)*3-4/2\n", "2*(3+(4-1))*5\n", "10/3/2\n")
def _(s): return str(eval(re.sub("/", "//", s.strip())))
@task("brackets", "Read one line. Print 'yes' if all brackets ()[]{} in it are balanced and properly nested, else 'no'. Ignore other characters.", "a(b)[c]{d}\n", "([)]\n", "((\n", "\n")
def _(s):
    st = []
    for c in s:
        if c in "([{": st.append(c)
        elif c in ")]}":
            if not st or st.pop() + c not in ("()", "[]", "{}"): return "no"
    return "no" if st else "yes"
@task("roman", "Read an integer from 1 to 3999. Print it as an upper case Roman numeral.", "1994", "3999", "4", "58")
def _(s):
    n = int(s); o = ""
    for v, r in zip((1000,900,500,400,100,90,50,40,10,9,5,4,1), "M CM D CD C XC L XL X IX V IV I".split()): o += r*(n//v); n %= v
    return o
@task("base", "Read a non-negative integer (up to 18446744073709551615) and a base from 2 to 36. Print the integer in that base with lower case digits.", "255 16", "0 2", "18446744073709551615 36", "10 2")
def _(s):
    n, b = ints(s); o = ""
    while True:
        o = "0123456789abcdefghijklmnopqrstuvwxyz"[n % b] + o; n //= b
        if not n: return o
@task("crc32", "Read all bytes of stdin. Print the standard CRC-32 (as used by zip, polynomial 0xEDB88320) as 8 lower case hex digits.", "123456789", "", "hello\n")
def _(s): import zlib; return f"{zlib.crc32(s.encode()):08x}"
@task("sha256", "Read all bytes of stdin. Print their SHA-256 digest as 64 lower case hex digits. Implement SHA-256 yourself.", "abc", "", "a" * 200)
def _(s): import hashlib; return hashlib.sha256(s.encode()).hexdigest()
@task("b64", "Read all bytes of stdin. Print them encoded as standard base64 with padding, on one line.", "Man", "Ma", "M", "hello world\n")
def _(s): import base64; return base64.b64encode(s.encode()).decode()
@task("rle", "Read one line of upper or lower case letters. Print its run-length encoding: each run as the letter followed by the run length, for example aaab gives a3b1.", "aaab\n", "abc\n", "zzzzzzzzzzzz\n")
def _(s): return "".join(m[0][0] + str(len(m[0])) for m in re.finditer(r"(.)\1*", s.strip()))
@task("lcs", "Read two lines (each up to 500 characters). Print the length of their longest common subsequence.", "ABCBDAB\nBDCABA\n", "abc\nxyz\n", "a" * 400 + "\n" + "a" * 300 + "\n")
def _(s):
    a, b = s.split("\n")[:2]; p = [0]*(len(b)+1)
    for x in a:
        q = [0]
        for j, y in enumerate(b): q.append(p[j]+1 if x == y else max(p[j+1], q[j]))
        p = q
    return str(p[-1])
@task("knap", "Read n and capacity W, then n pairs weight value. Print the maximum total value for a 0/1 knapsack.", "3 50 10 60 20 100 30 120", "1 5 6 10", "4 7 1 1 3 4 4 5 5 7")
def _(s):
    v = ints(s); W = v[1]; d = [0]*(W+1)
    for w, x in zip(v[2::2], v[3::2]):
        for c in range(W, w-1, -1): d[c] = max(d[c], d[c-w]+x)
    return str(d[W])
@task("bfs", "Read rows R and columns C, then R lines of a maze with S start, E end, # wall and . free. Print the fewest steps (up, down, left, right) from S to E, or -1.", "3 4\nS..#\n.#..\n...E\n", "1 3\nS#E\n", "2 2\nSE\n..\n")
def _(s):
    L = s.split("\n"); R, C = ints(L[0]); g = L[1:R+1]; q = [(r, c, 0) for r in range(R) for c in range(C) if g[r][c] == "S"]; seen = {q[0][:2]}
    for r, c, d in q:
        if g[r][c] == "E": return str(d)
        for a, b in ((r+1,c),(r-1,c),(r,c+1),(r,c-1)):
            if 0 <= a < R and 0 <= b < C and g[a][b] != "#" and (a, b) not in seen: seen.add((a, b)); q.append((a, b, d+1))
    return "-1"
@task("dijkstra", "Read n and m, then m lines u v w: undirected edges between nodes 1..n with positive weight. Print the shortest distance from node 1 to node n, or -1 if unreachable.", "4 4 1 2 1 2 3 2 3 4 3 1 4 10", "3 1 1 2 5", "2 2 1 2 9 1 2 4")
def _(s):
    v = ints(s); n = v[0]; d = [0] + [9**18]*(n-1)
    for _ in range(n):
        for i in range(2, len(v), 3):
            a, b, w = v[i]-1, v[i+1]-1, v[i+2]; d[a] = min(d[a], d[b]+w); d[b] = min(d[b], d[a]+w)
    return str(d[-1] if d[-1] < 9**17 else -1)
@task("queens", "Read n (1 to 9). Print the number of ways to place n queens on an n by n board so that none attack each other.", "8", "1", "3", "6")
def _(s): return {1:"1",2:"0",3:"0",4:"2",5:"10",6:"4",7:"40",8:"92",9:"352"}[int(s)]
@task("bigfact", "Read n (0 to 200). Print n factorial exactly.", "0", "25", "200")
def _(s): return str(math.factorial(int(s)))
@task("bigadd", "Read two non-negative decimal integers of up to 500 digits, one per line. Print their sum exactly, without leading zeros.", "999\n1\n", "0\n0\n", "9" * 400 + "\n" + "123\n")
def _(s): a, b = s.split(); return str(int(a) + int(b))
@task("csvsum", "Read CSV lines 'name,amount' (amount has exactly two decimals, may be negative). Print one line per name in order of first appearance: 'name total' with exactly two decimals.", "ann,1.10\nbob,2.00\nann,2.20\n", "x,-0.50\nx,0.25\n", "a,0.10\na,0.20\n")
def _(s):
    d = OrderedDict()
    for l in s.split(): n, a = l.split(","); d[n] = d.get(n, 0) + round(float(a)*100)
    return "\n".join(f"{n} {'-' if v < 0 else ''}{abs(v)//100}.{abs(v)%100:02d}" for n, v in d.items())
@task("life", "Read R, C and N, then R lines of a grid of # (alive) and . (dead). Print the grid after N steps of Conway's Game of Life. Cells outside the grid are always dead.", "5 5 1\n.....\n..#..\n..#..\n..#..\n.....\n", "3 3 2\n##.\n##.\n...\n", "4 4 3\n.#..\n..#.\n###.\n....\n")
def _(s):
    L = s.split("\n"); R, C, N = ints(L[0]); g = L[1:R+1]
    for _ in range(N):
        k = lambda r, c: sum(g[a][b] == "#" for a in range(max(0,r-1), min(R,r+2)) for b in range(max(0,c-1), min(C,c+2)) if (a, b) != (r, c))
        g = ["".join("#" if k(r,c) == 3 or (k(r,c) == 2 and g[r][c] == "#") else "." for c in range(C)) for r in range(R)]
    return "\n".join(g)
@task("weekday", "Read a date as YYYY-MM-DD (Gregorian calendar, year 1600 or later). Print the English day of the week, for example Monday.", "2026-12-23", "2000-02-29", "1900-03-01", "1600-01-01")
def _(s): import datetime; return datetime.date.fromisoformat(s.strip()).strftime("%A")
@task("hexdump", "Read all bytes of stdin. Print lines of up to 16 bytes: offset as 8 hex digits, two spaces, then the bytes as two-digit lower case hex separated by single spaces, with no trailing spaces. Print nothing for empty input.", "Hello, world! 12345\n", "", "0123456789abcdef")
def _(s): b = s.encode(); return "\n".join(f"{i:08x}  " + b[i:i+16].hex(" ") for i in range(0, len(b), 16))
assert len(T) == 30
