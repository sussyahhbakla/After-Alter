#!/usr/bin/env python3
"""Runs a program without any network but its own loopback, so that several at once do not meet and no test
reaches the internet.

  offline.py [--plain] [--readonly DIR]... COMMAND...

--plain       without root's right to read and write what file modes forbid (tests of read-only files need that)
--readonly    with DIR mounted read-only, for programs that should not write into the source tree

Only root can do this. For anybody else the command is simply run."""
import ctypes
import fcntl
import os
import socket
import struct
import subprocess
import sys

args = sys.argv[1:]
plain, readonly = False, []
while args and args[0].startswith("--"):
    if args[0] == "--plain":
        plain, args = True, args[1:]
    elif args[0] == "--readonly":
        readonly.append(args[1])
        args = args[2:]
    else:
        break
if not args:
    sys.exit(__doc__)
if os.geteuid() == 0:
    os.unshare(os.CLONE_NEWNET | (os.CLONE_NEWNS if readonly else 0))
    s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    get_flags, set_flags, up = 0x8913, 0x8914, 1
    flags = struct.unpack("16sh14x", fcntl.ioctl(s, get_flags, struct.pack("16sh14x", b"lo", 0)))[1]
    fcntl.ioctl(s, set_flags, struct.pack("16sh14x", b"lo", flags | up))
    s.close()
    if readonly:
        subprocess.run(["mount", "--make-rprivate", "/"], check=True)
        for d in readonly:
            subprocess.run(["mount", "--bind", d, d], check=True)
            subprocess.run(["mount", "-o", "remount,bind,ro", d], check=True)
        os.chdir(os.getcwd())
    if plain:
        libc = ctypes.CDLL(None, use_errno=True)
        for right in (1, 2):  # CAP_DAC_OVERRIDE, CAP_DAC_READ_SEARCH
            if libc.prctl(24, right, 0, 0, 0):  # PR_CAPBSET_DROP
                raise OSError(ctypes.get_errno(), "prctl")
os.execvp(args[0], args)
