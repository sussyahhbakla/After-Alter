#!/usr/bin/env python3
"""look.py [NAME…]: what each workflow's helpers are doing: phase, tool calls, last words, last command."""
import glob, json, os, sys, time
base = '/root/.claude/projects/-home-user/fae7bda3-29d0-5aed-908b-52e84079755a/subagents/workflows/'
runs = dict(gpu='wf_346fce03-2bd', window='wf_efb761d9-2ad', fonts='wf_64eb653e-310', media='wf_ffbd76c3-e13', footage='wf_b95f4c74-885',
            desktop='wf_141620d9-c01', deblur='wf_f7e7b6d4-228', session='wf_569522f9-bc2', manual='wf_b09d94cc-674', plasma='wf_e463ecd8-3a3')
extra = '/home/user/tools/runs.json'
if os.path.exists(extra):
    runs.update(json.load(open(extra)))
now = time.time()
for name in sys.argv[1:] or runs:
    for f in sorted(glob.glob(base + runs[name] + '/agent-*.jsonl'), key=os.path.getmtime):
        idle = (now - os.path.getmtime(f)) / 60
        n, words, use = 0, '', ''
        for line in open(f):
            try:
                d = json.loads(line)
            except ValueError:
                continue
            c = (d.get('message') or {}).get('content')
            if d.get('type') == 'assistant' and isinstance(c, list):
                for b in c:
                    if b.get('type') == 'tool_use':
                        n += 1
                        i = b['input']
                        use = d['timestamp'][11:16] + ' ' + str(i.get('description') or i.get('file_path') or i)[:110]
                    if b.get('type') == 'text' and b['text'].strip():
                        words = d['timestamp'][11:16] + ' ' + b['text'].strip().replace('\n', ' ')[:260]
        if idle < 45 or len(sys.argv) > 1:
            print(f'{name:8} {n:4} calls, quiet for {idle:3.0f} min | {words}\n{"":8} last: {use}')
