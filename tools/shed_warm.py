#!/usr/bin/env python3
"""shed_warm.py: moves the compiler's scratch folders of the shared base layer aside, one crate at a time (a rename, so that a
checkout that knows the folder still has all of it, and one that does not sees none), never of a crate that is being compiled.
shed_warm.py --delete: deletes what was moved, if no program has a file of it open. The compiler starts afresh where they are missing."""
import glob, os, shutil, sys
warm, aside = '/home/user/warm/target/debug/incremental', '/home/user/warm/old-incremental'

def used():
    crates, opened = set(), 0
    for p in glob.glob('/proc/[0-9]*'):
        try:
            args = open(p + '/cmdline', 'rb').read().decode(errors='replace').split('\0')
            crates |= {args[i + 1] for i, a in enumerate(args[:-1]) if a == '--crate-name'}
            opened += open(p + '/maps').read().count('old-incremental')
            opened += sum('old-incremental' in os.readlink(f) for f in glob.glob(p + '/fd/*'))
        except OSError:
            pass
    return crates, opened

if '--delete' in sys.argv:
    crates, opened = used()
    if opened:
        sys.exit(f'{opened} files are open: not now')
    n = len(os.listdir(aside))
    shutil.rmtree(aside)
    print(f'deleted {n} folders')
else:
    os.makedirs(aside, exist_ok=True)
    moved, left = 0, []
    for folder in sorted(os.listdir(warm)):
        if folder.rsplit('-', 1)[0] in used()[0]:
            left.append(folder)
            continue
        os.rename(f'{warm}/{folder}', f'{aside}/{folder}')
        moved += 1
    print(f'moved {moved}, left because they are being compiled: {left}')
