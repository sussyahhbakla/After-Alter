import json, re, collections
src = open('/home/user/wt/aa/crates/bae-catalog/src/keys.rs', encoding='utf-8').read()
rows = re.findall(r'^\s*k\("((?:[^"\\]|\\.)*)", "((?:[^"\\]|\\.)*)", "((?:[^"\\]|\\.)*)", "((?:[^"\\]|\\.)*)", (?:r#"(.*?)"#|"((?:[^"\\]|\\.)*)"), (\w+), (\w+), ([^)]*)\),', src, re.M)
print(len(rows), 'rows in KEYS read,', len(re.findall(r'^\s*k\(', src, re.M)), 'calls of k( in the file')
ALIAS = {'home':'Home','end':'End','delete':'Backspace','fwddel':'Del','enter':'Enter','return':'Return','downarrow':'Down','uparrow':'Up','leftarrow':'Left','rightarrow':'Right',
 'backslash':'\\','comma':',','esc':'Esc','escape':'Esc','tab':'Tab','space':'Space','pageup':'PgUp','pagedown':'PgDown','pgup':'PgUp','pgdn':'PgDown','insert':'Ins','spacebar':'Space'}
tokens = collections.Counter()
def norm(chord):
    parts = re.split(r'(?<=.)\+(?=.)', chord)
    mods, key = set(), None
    for p in parts:
        if p in ('Ctrl','Alt','Shift','macControl','Meta','Win'): mods.add(p)
        else: key = p
    tokens[key] += 1
    k = ALIAS.get((key or '').lower(), key)
    return frozenset(mods), (k.upper() if k and len(k) == 1 else k)
bae = collections.defaultdict(list)
for ctx, cmd, keys, action, p1, p2, owner, status, flags in rows:
    if not keys: continue
    for c in keys.replace('\\\\','\\').split('|'):
        if 'macControl' in c: continue
        bae[norm(c)].append((ctx, cmd, c, action, p1 or p2, status, flags))
print(len(bae), 'different chords; key words used:', sorted(t for t in tokens if t and len(t) > 1))
SHIFTED = {'~':'`','!':'1','@':'2','#':'3','$':'4','%':'5','^':'6','&':'7','*':'8','(':'9',')':'0','_':'-','+':'=','{':'[','}':']','|':'\\',':':';','"':"'",'<':',','>':'.','?':'/'}
kde = json.load(open('/home/user/tmp/plasma/files/kga.json'))
hits = 0; n = 0
for r in kde:
    for c in r['keys']:
        n += 1
        parts = re.split(r'(?<=.)\+(?=.)', c)
        mods = {p for p in parts[:-1]}; key = parts[-1]
        if key in SHIFTED: key = SHIFTED[key]; mods.add('Shift')
        k = (frozenset(mods), key.upper() if len(key) == 1 else key)
        if k in bae:
            hits += 1
            print(f"CLASH {c:14} KDE: {r['component']} / {r['name']}")
            for b in bae[k]: print('        BAE:', b)
print(n, 'keys of KDE compared,', hits, 'clash')
