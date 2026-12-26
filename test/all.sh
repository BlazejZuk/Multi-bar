#!/bin/bash
# Runs everything side by side and prints failures and totals.
cd "$(dirname "$0")"
one() { D=:7 PFX=/tmp/wp4 timeout 240 "$@"; }; two() { D=:8 PFX=/tmp/wp5 timeout 170 "$@"; }; three() { D=:9 PFX=/tmp/wp6 timeout 170 "$@"; }
rm -f /tmp/r[1-9a-s]
(one ./part.sh "settings group=1" "# our panel for sound" >/tmp/r1 2>&1; one ./run.sh >/tmp/r4 2>&1; one ./settings.sh >/tmp/r9 2>&1; one ./files.sh >/tmp/rn 2>&1; one ./states.sh >/tmp/rl 2>&1; one ./crash.sh >/tmp/ro 2>&1; one ./preview.sh >/tmp/rg 2>&1; one ./random.sh >/tmp/ri 2>&1; PARTS=settings one ./keys.sh >/tmp/rp 2>&1; one ./help.sh >/tmp/rr 2>&1; KINDS="1 2 3 4 5 6 13" one ./follow.sh >/tmp/rc 2>&1) &
(two ./part.sh "# our panel for sound" "# the clock on the designer" >/tmp/r2 2>&1; WINBAR=1 two ./run.sh >/tmp/r5 2>&1; two ./options.sh >/tmp/ra 2>&1; two ./calm.sh >/tmp/rf 2>&1; two ./pages.sh >/tmp/rh 2>&1; two ./order.sh >/tmp/rs 2>&1; D=:13 TWO=:8 PFX=/tmp/wp5 timeout 100 ./alone.sh >/tmp/rj 2>&1; KINDS="7 8 9 10 11 12 14" two ./follow.sh >/tmp/rd 2>&1) &
(three ./rules.sh >/tmp/r8 2>&1; three ./pictures.sh >/tmp/rb 2>&1; three ./clicks.sh >/tmp/re 2>&1; three ./every.sh >/tmp/rk 2>&1; three ./small.sh >/tmp/rm 2>&1; PARTS=bars three ./keys.sh >/tmp/rq 2>&1; three ./part.sh "# the clock on the designer" >/tmp/r3 2>&1; D=:10 PFX=/tmp/wp6 timeout 100 ./monitors.sh >/tmp/r6 2>&1; D=:11 PFX=/tmp/wp6 timeout 100 ./monitors.sh >/tmp/r7 2>&1) & wait
grep -aE "FAIL|[0-9] passed" /tmp/r[1-9a-s]
