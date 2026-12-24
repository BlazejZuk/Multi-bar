#!/bin/bash
# One stretch of features.sh, from one of its comments up to another: test/part.sh "# number keys" "# with Start"
cd "$(dirname "$0")"; f=part$$.sh; trap 'rm -f $f' EXIT TERM; end='$'; [ -n "$2" ] && end="/^$2/"
{ sed -n '1,/^settings group=1/p' features.sh | sed '$d'; sed -n "/^$1/,$end p" features.sh | { [ -n "$2" ] && sed '$d' || cat; }; [ -n "$2" ] && echo finish; } > $f
bash $f
