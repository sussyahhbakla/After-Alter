"""snapshot.py FROM TO: a copy of a build folder that costs no room: large files, which the compiler replaces and never
writes into, are linked; small ones are copied. Whiteouts of the overlay are made again."""
import os, shutil, stat, sys
src, dst = sys.argv[1:3]
linked = copied = 0
for root, dirs, files in os.walk(src):
    rel = os.path.relpath(root, src)
    out = os.path.normpath(os.path.join(dst, rel))
    os.makedirs(out, exist_ok=True)
    if os.path.basename(root) == 'incremental':
        dirs[:] = []
    for f in files:
        a, b = os.path.join(root, f), os.path.join(out, f)
        s = os.lstat(a)
        if stat.S_ISCHR(s.st_mode):
            os.mknod(b, s.st_mode, s.st_rdev)
        elif stat.S_ISREG(s.st_mode) and s.st_size >= 65536:
            os.link(a, b); linked += 1
        else:
            shutil.copy2(a, b, follow_symlinks=False); copied += 1
for root, dirs, files in os.walk(src, topdown=False):
    rel = os.path.relpath(root, src)
    out = os.path.normpath(os.path.join(dst, rel))
    s = os.stat(root)
    if os.path.isdir(out):
        for x in os.listxattr(root):
            os.setxattr(out, x, os.getxattr(root, x))
        os.utime(out, ns=(s.st_atime_ns, s.st_mtime_ns))
print(linked, 'linked', copied, 'copied')
