#!/bin/bash
# examiner.sh 9|11: BAE's answers to the examiner in that Wine
. /home/user/tmp/aex-real/scripts/env$1.sh; . /home/user/tmp/aex-real/scripts/common.sh
cd /home/user/w/aex-real
export EXAMINER_WORK=$R/examiner$1 HOME=$R/home
mkdir -p $EXAMINER_WORK
time python3 tools/aex-examiner/run.py bae $SAMPLES/examiner.dll $BAE $RUNNER
