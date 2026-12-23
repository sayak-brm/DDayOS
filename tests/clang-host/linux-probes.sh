apt-get update -qq; apt-get install -y -qq --no-install-recommends python3-venv >/dev/null 2>&1; python3 -m venv /v && /v/bin/pip install -q wasmtime 2>&1 | tail -1
H=/p/repo/tests/clang-host/clanghost.py; C=/p/files/clangtest; cp $C/pkg/package/gen/llvm.core.wasm /tmp/; cp -r $C/res/usr /tmp/usr
/v/bin/python $H precompile /tmp/llvm.core.wasm /tmp/c.cwasm; /v/bin/python $H cc /tmp/c.cwasm /tmp/usr $C/hello.c /tmp/h.wasm -std=c11 -O2; /v/bin/python $H run /tmp/h.wasm
echo SECRET-MARKER-9 > /tmp/secret.txt; cp /tmp/secret.txt /tmp/usr/include/ctl.txt
t(){ printf "$2\n" > /tmp/a.c; rm -f /tmp/a.wasm; /v/bin/python $H cc /tmp/c.cwasm /tmp/usr /tmp/a.c /tmp/a.wasm -std=c23 >/tmp/o 2>&1; r=$?; cat /tmp/o /tmp/a.wasm 2>/dev/null | grep -aq SECRET-MARKER && l=LEAK || l=no-leak; echo "$1 rc=$r $l"; }
P='#include <stdio.h>\n'
for f in /usr/include/ctl.txt /tmp/secret.txt ../../../tmp/secret.txt; do t "include $f" "#include \"$f\"\nint main(void){}"; t "embed $f" "${P}const char s[]={\n#embed \"$f\"\n,0};int main(void){puts(s);}"; t "incbin $f" "${P}__asm__(\".section .data.s,\\\\\"\\\\\",@\\\\ns:.incbin \\\\\"$f\\\\\"\\\\n.size s,16\\\\n\");extern char s[];int main(void){puts(s);}"; done
