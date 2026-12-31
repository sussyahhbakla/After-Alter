#!/bin/bash
# TREE=/path/of/the/checkout release.sh: the package from that tree, as the coordinator will make it: tools/linux/package.sh as root in the Ubuntu
# overlay, inside the memory limit. It waits in the line for builds like everybody else; when it is its turn and there are
# not 7 GB of memory and MIN MB of disk, the others go first. It ends itself when less than LEAST MB of disk are left.
export TREE=${TREE:?}; D=/home/user/tmp/desktop; L=$D/release.log; MIN=${MIN:-6300}; LEAST=${LEAST:-4200}
free_disk() { df --output=avail -BM /home | tail -1 | tr -dc 0-9; }
free_memory() { awk '/MemAvailable/ {print int($2/1024)}' /proc/meminfo; }
line=/tmp/cargo-line; mkdir -p $line; new() { ticket="$line/$(date +%s%N).$$"; : >"$ticket"; }; new
trap 'rm -f "$ticket"' EXIT
while :; do
  for first in "$line"/*; do [ -d "/proc/${first##*.}" ] && break; rm -f "$first"; done
  if [ "$first" = "$ticket" ]; then
    if (( $(free_disk) < MIN || $(free_memory) < 7000 )); then
      echo "$(date -u +%H:%M:%S) lets others go first: $(free_disk) MB on the disk, $(free_memory) MB of memory" >$D/release.waits
      rm -f "$ticket"; sleep 5; new
    else for n in 1 2; do exec 9>"/tmp/cargo-slot-$n"; flock -n 9 && break 2; exec 9>&-; done; fi
  fi
  sleep 1
done
rm -f "$ticket" $D/release.waits
# (A group of its own with 7 GB: when it needs more, it is ended and not the program of another helper.)
G=/sys/fs/cgroup/memory/bae-release; [ -d $G ] || mkdir $G; echo 7G > $G/memory.limit_in_bytes
echo $$ > $G/cgroup.procs
echo 0 > /sys/fs/cgroup/memory/bae-release/memory.max_usage_in_bytes
s=$(date +%s); f=$(free_disk); least=$f; date -u +"== begins at %H:%M:%S, $f MB on the disk, $(free_memory) MB of memory" >$L.new
nice -n 10 /home/user/tools/release/ubuntu.sh env CARGO_BUILD_JOBS=3 PATH=/root/.cargo/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin \
  HTTPS_PROXY="$HTTPS_PROXY" https_proxy="$https_proxy" SSL_CERT_FILE="$SSL_CERT_FILE" CURL_CA_BUNDLE="$CURL_CA_BUNDLE" \
  CARGO_TARGET_DIR=$D/target tools/linux/package.sh ${PACKAGE_ARGS:---out $D/out} >>$L.new 2>&1 & pid=$!
while kill -0 $pid 2>/dev/null; do
  n=$(free_disk); (( n < least )) && least=$n
  if (( n < LEAST )); then echo "ended by hand: the disk is full" >>$L.new; kill -TERM $pid; sleep 5; break; fi
  sleep 3
done
wait $pid; r=$?
echo "== ended with $r after $(( $(date +%s) - s )) s, most memory $(( $(cat /sys/fs/cgroup/memory/bae-release/memory.max_usage_in_bytes) >> 20 )) MiB, limit hit $(cat /sys/fs/cgroup/memory/bae-release/memory.failcnt) times, disk $f MB -> least $least MB; target $(du -sh $D/target | cut -f1)" >>$L.new
mv $L.new $L; tail -25 $L
# (Out of the group again, which can go then.)
echo $$ > /sys/fs/cgroup/memory/cgroup.procs; rmdir $G 2>/dev/null
