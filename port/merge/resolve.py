#!/usr/bin/env python3
"""resolve.py FILE HOW...: takes the conflicts of FILE one after the other: `ours`, `theirs`, `both` (ours, then theirs), or
`text:...` (exactly this, with \\n). Says what it did; fails when the number does not fit."""
import re, sys
f, hows = sys.argv[1], sys.argv[2:]
s = open(f, encoding='utf-8').read()
pat = re.compile(r'<<<<<<< [^\n]*\n(.*?)(?:\|\|\|\|\|\|\| [^\n]*\n.*?)?=======\n(.*?)>>>>>>> [^\n]*\n', re.S)
found = pat.findall(s)
assert len(found) == len(hows), f'{len(found)} conflicts, {len(hows)} answers'
it = iter(hows)
def one(m):
    how = next(it)
    a, b = m.group(1), m.group(2)
    return {'ours': a, 'theirs': b, 'both': a + b}.get(how) if how in ('ours', 'theirs', 'both') else how.removeprefix('text:').encode().decode('unicode_escape')
s = pat.sub(one, s)
assert '<<<<<<<' not in s and '>>>>>>>' not in s
open(f, 'w', encoding='utf-8').write(s)
print(f, 'resolved:', ', '.join(h[:40] for h in hows))
