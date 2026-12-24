"""Two builds of one library: each function's instructions (names' hashes and addresses taken out) and the constants' bytes"""
import collections, re, subprocess, sys
def functions(path):
    text = subprocess.run(['xcrun', 'llvm-objdump', '-d', '--no-show-raw-insn', '--no-leading-addr', path], capture_output=True, text=True).stdout
    found, name, body = collections.defaultdict(list), None, []
    for line in text.splitlines():
        m = re.match(r'^(?:[0-9a-f]+ )?<(.*)>:$', line)
        if m:
            if name: found[name].append(tuple(body))
            name, body = re.sub(r'17h[0-9a-f]{16}E|_R[A-Za-z0-9]*Cs[0-9a-zA-Z]+_|Cs[0-9a-zA-Z]+_', '', m.group(1)), []
        elif name and line.strip():
            t = re.sub(r'<[^>]*>|0x[0-9a-f]+|;.*$', '#', line.strip())
            t = re.sub(r'#0?x?[0-9a-f]+', '#', t)
            body.append(re.sub(r'\s+', ' ', t))
    if name: found[name].append(tuple(body))
    return found
def section(path, seg, sec):
    out = subprocess.run(['otool', '-X', '-s', seg, sec, path], capture_output=True, text=True).stdout
    return bytes.fromhex(''.join(''.join(l.split('\t')[1].split()) for l in out.splitlines() if '\t' in l))
a, b = map(functions, sys.argv[1:3])
bodies = [collections.Counter(x for v in f.values() for x in v) for f in (a, b)]
both = bodies[0] & bodies[1]
for who, c in zip(('own', "Linux's"), bodies): print(who, sum(c.values()), 'functions,', sum(len(k) * n for k, n in c.items()), 'instructions')
print('the same in both', sum(both.values()), 'functions,', sum(len(k) * n for k, n in both.items()), 'instructions')
for who, f, o in (('own', a, bodies[1]), ("Linux's", b, bodies[0])):
    left = [(len(x), n) for n, v in f.items() for x in v if x not in o]
    left.sort(reverse=True)
    print('only in', who, len(left)); [print('  ', l, n[:150]) for l, n in left[:12]]
for seg, sec in (('__TEXT', '__literal8'), ('__TEXT', '__literal16'), ('__TEXT', '__literal4'), ('__TEXT', '__const')):
    x, y = (section(p, seg, sec) for p in sys.argv[1:3])
    size = {'__literal16': 16, '__literal4': 4}.get(sec, 8)
    X, Y = ({z[i:i + size] for i in range(0, len(z), size)} for z in (x, y))
    print(seg, sec, len(x), len(y), 'values', len(X), len(Y), 'only own', len(X - Y), "only Linux's", len(Y - X))
