#!/bin/bash
# guard.sh NAME COMMAND...: runs COMMAND and writes to ~/guard-NAME.log when it begins and ends, with its exit code (143 = SIGTERM, 134 = abort),
# and when SIGTERM or SIGHUP reach this script itself, which goes on waiting then.
name=$1; shift; log=~/guard-$name.log; say() { printf '%s %s\n' "$(date +%T.%3N)" "$*" >>"$log"; }
trap 'say "the guard got SIGTERM"' TERM; trap 'say "the guard got SIGHUP"' HUP
"$@" & child=$!; say "started $child"
while :; do wait $child; code=$?; kill -0 $child 2>/dev/null || break; done
say "ended with code $code"; sync
