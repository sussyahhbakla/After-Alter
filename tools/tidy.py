#!/usr/bin/env python3
"""tidy.py [--dry] [--loop MINUTES]: keeps the disk from filling up while the helpers build.

When less than WANTED GB are free it deletes from the build folders of our checkouts what cargo makes again by itself
and nobody has used lately, the oldest first, until there is room:
  - libraries and programs made from sources that were changed since (cargo makes them again at the next build anyway),
  - the compiler's scratch folders (target/debug/incremental) of crates not compiled for 15 minutes (8 below 12 GB, 3 below 9 GB),
  - test programs made more than 20 minutes ago (10 below 9 GB).
The first and the last only in checkouts where no cargo works (one that waits in the queue has not begun; a long run of
tests makes all its programs first and starts one after the other).
Never what a running program uses. Deletes through the mounted folders, not under them."""
import glob, os, shutil, sys, time

WANTED = 14
ROOM = 3          # and that much more, so that it does not start again at once
dry = '--dry' in sys.argv


def free():
    s = os.statvfs('/home/user')
    return s.f_bavail * s.f_frsize / 2**30


def size(path):
    total = 0
    for root, _, files in os.walk(path):
        for f in files:
            try:
                total += os.lstat(os.path.join(root, f)).st_blocks * 512
            except OSError:
                pass
    return total


def running():
    """The programs that run, (checkout's scratch folder, crate) of every compiler at work, where cargos are."""
    programs, compiled, busy = set(), set(), []
    for p in glob.glob('/proc/[0-9]*'):
        try:
            programs.add(os.readlink(p + '/exe'))
            args = open(p + '/cmdline', 'rb').read().decode(errors='replace').split('\0')
            # (Not the queue's script of the same name: its program is bash.)
            if os.path.basename(os.readlink(p + '/exe')) == 'cargo':
                busy.append(os.readlink(p + '/cwd') + '/')
        except OSError:
            continue
        crate = next((args[i + 1] for i, a in enumerate(args[:-1]) if a == '--crate-name'), None)
        for a in args:
            if a.startswith('incremental=') and crate:
                compiled.add((os.path.realpath(a[12:]), crate))
    return programs, compiled, busy


def scratch_age():
    """How long the compiler's scratch files of a crate must have been left alone, in seconds: less when it gets tight."""
    f = free()
    return 15 * 60 if f >= 12 else 8 * 60 if f >= 9 else 3 * 60


def outdated(up, checkout, target):
    """The libraries and programs under `up` that were made from sources changed since."""
    times = {}

    def changed(path):
        if path not in times:
            try:
                times[path] = os.path.getmtime(path)
            except OSError:
                times[path] = float('inf')
        return times[path]

    for note in glob.glob(up + '/debug/build/*/*/out/*.d') + glob.glob(up + '/*/debug/build/*/*/out/*.d'):
        try:
            made = os.path.getmtime(note)
            lines = open(note).read().splitlines()
        except OSError:
            continue
        sources = {s for line in lines if ': ' in line and not line.startswith('#') for s in line.split(': ', 1)[1].split()}
        paths = [s if s.startswith('/') else checkout + s for s in sources]
        if not any(changed(p) > made for p in paths if p.startswith(checkout) and not p.startswith(target)):
            continue
        folder, stem = os.path.dirname(note), os.path.basename(note)[:-2]
        for name in (f'lib{stem}.rlib', f'lib{stem}.rmeta', stem):
            path = f'{folder}/{name}'
            if os.path.isfile(path):
                yield path


def candidates():
    now = time.time()
    programs, compiled, busy = running()
    for up in glob.glob('/home/user/overlay/*/up'):
        name = up.split('/')[-2]
        target = '/home/user/wt/aa/target' if name == 'aa' else f'/home/user/w/{name}/target'
        if not os.path.ismount(target):
            continue
        # (The second: what is built for Windows, target/x86_64-pc-windows-gnu.)
        for folder in glob.glob(up + '/debug/incremental/*') + glob.glob(up + '/*/debug/incremental/*'):
            if not os.path.isdir(folder):       # only the mark that the lower layer's folder is deleted
                continue
            crate = os.path.basename(folder).rsplit('-', 1)[0]
            there = target + os.path.dirname(folder)[len(up):]
            if (os.path.realpath(there), crate) in compiled:
                continue
            try:
                last = max([os.stat(folder).st_mtime] + [os.stat(s).st_mtime for s in glob.glob(folder + '/*')])
            except OSError:
                continue
            if now - last > scratch_age():
                yield last, name, f'{there}/{os.path.basename(folder)}', size(folder)
        checkout = os.path.dirname(target) + '/'
        if any(folder.startswith(checkout) for folder in busy):
            continue
        useless = set()
        for path in outdated(up, checkout, target):
            there = target + path[len(up):]
            if there not in programs and there not in useless:
                useless.add(there)
                yield 0, name, there, os.lstat(path).st_blocks * 512
        old = 20 * 60 if free() >= 9 else 10 * 60
        for program in glob.glob(up + '/debug/build/*/*/out/*'):
            try:
                s = os.stat(program)
            except OSError:
                continue
            inside = program[len(up) + 1:]
            crate_hash = inside.split('/')[3]
            path = f'{target}/{inside}'
            if (s.st_size < 20e6 or not s.st_mode & 0o100 or not os.path.isfile(program)
                    or not program.endswith('-' + crate_hash) or path in programs or path in useless):
                continue
            if now - s.st_mtime > old:
                yield s.st_mtime, name, path, s.st_blocks * 512


def tidy():
    before = free()
    if before >= WANTED and not dry:
        return
    gone, count, by = 0, 0, {}
    for last, name, path, bytes_ in sorted(candidates()):
        if not dry and free() >= WANTED + ROOM:
            break
        if not dry:
            try:
                shutil.rmtree(path) if os.path.isdir(path) else os.remove(path)
            except OSError as e:
                print(f'  {path}: {e}', flush=True)
                continue
        gone += bytes_
        count += 1
        kind = 'scratch' if '/incremental/' in path else 'outdated' if not last else 'tests'
        by[f'{name} {kind}'] = by.get(f'{name} {kind}', 0) + bytes_
        if dry:
            print(time.strftime('%H:%M', time.gmtime(last)), f'{bytes_ / 2**20:6.0f} MB', path)
    parts = ', '.join(f'{k} {v / 2**30:.1f}' for k, v in sorted(by.items(), key=lambda x: -x[1]))
    print(f'{time.strftime("%H:%M", time.gmtime())} {"would delete" if dry else "deleted"} {count} things, '
          f'{gone / 2**30:.1f} GB ({parts}); free {before:.1f} -> {free():.1f} GB', flush=True)


minutes = int(sys.argv[sys.argv.index('--loop') + 1]) if '--loop' in sys.argv else 0
end = time.time() + minutes * 60
tidy()
while time.time() < end:
    time.sleep(45)
    tidy()
    if free() < 4:      # (Ending is how the coordinator hears of it.)
        print(f'{time.strftime("%H:%M", time.gmtime())} only {free():.1f} GB are free, and nothing is left to delete')
        sys.exit(3)
