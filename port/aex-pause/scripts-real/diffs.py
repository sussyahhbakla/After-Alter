import sys, os, collections, importlib.util
os.environ.setdefault("EXAMINER_WORK", sys.argv[1])
spec = importlib.util.spec_from_file_location("run", "/home/user/w/aex-real/tools/aex-examiner/run.py")
run = importlib.util.module_from_spec(spec); spec.loader.exec_module(run)
ours = run.read(run.work / "bae/answers.tsv", last=True)
theirs = run.read(run.kept)
known = run.looked_at()
g = collections.OrderedDict()
for key, said in theirs.items():
    if key not in ours or said & ours[key]: continue
    if any(k.match(f"{key[0]} {key[1]} [{key[2]}]") for k in known): continue
    g.setdefault((key[0], key[1], str(sorted(said)), str(sorted(ours[key]))), []).append(key[2])
for (a, b, t, o), w in g.items():
    print(f"{a} | {b} | AE {t[:110]} | BAE {o[:110]} | {len(w)}x {w[0]}{' … ' + w[-1] if len(w) > 1 else ''}")
print(len(g), "questions,", sum(map(len, g.values())), "answers")
