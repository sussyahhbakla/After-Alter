#!/usr/bin/env python3
"""pick_hunks.py FILE MARKER...: stages of FILE only the changes in which one of the words is (in an added or removed line)."""
import re, subprocess, sys
file, markers = sys.argv[1], sys.argv[2:]
patch = subprocess.run(['git', 'diff', '-U2', '--', file], capture_output=True, text=True, check=True).stdout
head, *hunks = re.split(r'(?m)^(?=@@ )', patch)
def changed(hunk): return '\n'.join(l for l in hunk.split('\n')[1:] if l[:1] in '+-')
chosen = [h for h in hunks if any(m in changed(h) for m in markers)]
unused = [m for m in markers if not any(m in changed(h) for h in hunks)]
if unused or not chosen: sys.exit(f'{file}: nothing has {unused or markers}')
r = subprocess.run(['git', 'apply', '--cached', '--recount', '-'], input=head + ''.join(chosen), text=True)
print(f'{file}: {len(chosen)} of {len(hunks)}'); sys.exit(r.returncode)
