#!/usr/bin/env python3
"""A folder that can stop answering, as a share does whose server is gone: the files of SOURCE at FOLDER, through FUSE.

  share.py SOURCE FOLDER      until it is ended or FOLDER is unmounted

While it is stopped (SIGSTOP), everybody who asks for something in FOLDER waits; after SIGCONT it answers again. It
mounts FOLDER itself: as root, best in a mount namespace of its own (leaving_check.py makes one)."""
import ctypes
import errno
import os
import stat
import struct
import sys

source, target = map(os.path.abspath, sys.argv[1:3])
fuse = os.open("/dev/fuse", os.O_RDWR)
libc = ctypes.CDLL(None, use_errno=True)
NOSUID_NODEV = 2 | 4
options = f"fd={fuse},rootmode=40000,user_id={os.getuid()},group_id={os.getgid()}"
if libc.mount(b"share", target.encode(), b"fuse.share", NOSUID_NODEV, options.encode()):
    sys.exit(f"{target}: {os.strerror(ctypes.get_errno())}")
# What the kernel calls a file by a number.
paths, nodes, last = {1: source}, {source: 1}, 1


def attributes(path):
    s = os.lstat(path)
    times = [divmod(t, 10**9) for t in (s.st_atime_ns, s.st_mtime_ns, s.st_ctime_ns)]
    return struct.pack("<6Q10I", s.st_ino, s.st_size, s.st_blocks, *(t[0] for t in times), *(t[1] for t in times), s.st_mode, s.st_nlink, s.st_uid, s.st_gid, 0, 4096, 0)


def entry(folder, name):
    global last
    path = os.path.join(folder, name)
    found = attributes(path)
    if path not in nodes:
        last += 1
        nodes[path], paths[last] = last, path
    return struct.pack("<4Q2I", nodes[path], 0, 0, 0, 0, 0) + found


def forget(path):
    for p in [p for p in nodes if p == path or p.startswith(path + "/")]:
        paths.pop(nodes.pop(p))


def names(data):
    return [os.fsdecode(name) for name in data.split(b"\0")]


def opened(path, flags, mode=0):
    return struct.pack("<Q2I", os.open(path, flags & ~os.O_NOFOLLOW, mode), 0, 0)


def set_attributes(path, data):
    valid, _, _, size, _, atime, mtime, _, atime_ns, mtime_ns, _, mode = struct.unpack_from("<2I6Q4I", data)
    if valid & 1:
        os.chmod(path, stat.S_IMODE(mode))
    if valid & 8:
        os.truncate(path, size)
    if valid & 48:
        now = os.stat(path)
        os.utime(path, ns=(atime * 10**9 + atime_ns if valid & 16 else now.st_atime_ns, mtime * 10**9 + mtime_ns if valid & 32 else now.st_mtime_ns))


def listing(path, offset, size):
    out = b""
    for at, name in enumerate([".", "..", *sorted(os.listdir(path))][offset:], offset + 1):
        name = os.fsencode(name)
        one = struct.pack("<2Q2I", at, at, len(name), 0) + name
        one += bytes(-len(one) % 8)
        if len(out) + len(one) > size:
            break
        out += one
    return out


def answer(what, path, data):
    match what:
        case 1:  # LOOKUP
            return entry(path, names(data)[0])
        case 3 | 4:  # GETATTR, SETATTR
            if what == 4:
                set_attributes(path, data)
            return struct.pack("<Q2I", 0, 0, 0) + attributes(path)
        case 9:  # MKDIR
            name = names(data[8:])[0]
            os.mkdir(os.path.join(path, name), struct.unpack_from("<I", data)[0] & 0o777)
            return entry(path, name)
        case 10 | 11:  # UNLINK, RMDIR
            gone = os.path.join(path, names(data)[0])
            (os.unlink if what == 10 else os.rmdir)(gone)
            forget(gone)
            return b""
        case 12 | 45:  # RENAME, RENAME2
            folder, flags = struct.unpack_from("<QI", data)
            if what == 45 and flags:
                raise OSError(errno.EINVAL, "only the plain one")
            old, new = names(data[8 if what == 12 else 16:])[:2]
            old, new = os.path.join(path, old), os.path.join(paths[folder], new)
            os.rename(old, new)
            forget(new)
            for p in [p for p in nodes if p == old or p.startswith(old + "/")]:
                node = nodes.pop(p)
                paths[node] = new + p[len(old):]
                nodes[paths[node]] = node
            return b""
        case 14:  # OPEN
            return opened(path, struct.unpack_from("<I", data)[0])
        case 35:  # CREATE
            flags, mode = struct.unpack_from("<2I", data)
            name = names(data[16:])[0]
            handle = opened(os.path.join(path, name), flags | os.O_CREAT, stat.S_IMODE(mode))
            return entry(path, name) + handle
        case 15:  # READ
            handle, offset, size = struct.unpack_from("<2QI", data)
            return os.pread(handle, size, offset)
        case 16:  # WRITE
            handle, offset, size = struct.unpack_from("<2QI", data)
            return struct.pack("<2I", os.pwrite(handle, data[40:40 + size], offset), 0)
        case 18:  # RELEASE
            os.close(struct.unpack_from("<Q", data)[0])
            return b""
        case 17:  # STATFS
            s = os.statvfs(path)
            return struct.pack("<5Q10I", s.f_blocks, s.f_bfree, s.f_bavail, s.f_files, s.f_ffree, s.f_bsize, 255, s.f_frsize, *[0] * 7)
        case 26:  # INIT
            return struct.pack("<4I2H2I2H8I", 7, 31, 131072, 0, 12, 9, 131072, 1, 32, 0, *[0] * 8)
        case 27:  # OPENDIR
            return bytes(16)
        case 28:  # READDIR
            return listing(path, *struct.unpack_from("<QI", data, 8))
        case 20 | 25 | 29 | 30 | 34:  # FSYNC, FLUSH, RELEASEDIR, FSYNCDIR, ACCESS
            return b""
    raise OSError(errno.ENOSYS, "not known here")


while True:
    try:
        request = os.read(fuse, 1 << 20)
    except OSError as error:
        if error.errno in (errno.EINTR, errno.ENOENT):
            continue
        break  # (Unmounted.)
    what, number, node = struct.unpack_from("<I2Q", request, 4)
    if what in (2, 36, 42):  # FORGET, INTERRUPT, BATCH_FORGET
        continue
    try:
        code, said = 0, answer(what, paths.get(node), request[40:])
    except OSError as error:
        code, said = -(error.errno or errno.EIO), b""
    except (KeyError, TypeError):  # (Of a file that is gone.)
        code, said = -errno.ENOENT, b""
    try:
        os.write(fuse, struct.pack("<IiQ", 16 + len(said), code, number) + said)
    except OSError:
        pass  # (Nobody waits for it any more.)
