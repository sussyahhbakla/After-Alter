#!/bin/bash
# disk_watch.sh [GB] [MINUTES]: ends when less than GB (4) stay free for two minutes although tidy.py deletes what it can, so that whoever
# started it in the background hears of it; or when MINUTES (115) are over.
gb=${1:-4} end=$(( $(date +%s) + ${2:-115} * 60 )) low=0
while [ "$(date +%s)" -lt "$end" ]; do
  free=$(df --output=avail -B1M /home/user | tail -1)
  if [ "$free" -lt $((gb * 1024)) ]; then low=$((low + 1)); else low=0; fi
  if [ "$low" -ge 4 ]; then echo "$(date -u +%H:%M) only $free MB are free"; exit 3; fi
  sleep 30
done
echo "$(date -u +%H:%M) time is over, $free MB free"
