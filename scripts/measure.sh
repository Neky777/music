#!/bin/bash
set -euo pipefail
pid="${1:-$(pgrep -x between-music | head -1)}"
seconds="${2:-15}"
echo "pid=$pid"
sample "$pid" 1 -file "/tmp/between-$pid.sample" >/dev/null 2>&1
grep -E 'Physical footprint' "/tmp/between-$pid.sample"
rm -f "/tmp/between-$pid.sample"
python3 - "$pid" "$seconds" <<'PY'
import time,sys,subprocess
def stat():
    rss,cpu=subprocess.check_output(['ps','-p',sys.argv[1],'-o','rss=,time='],text=True).split()
    return float(rss)/1024,sum(float(n)*60**i for i,n in enumerate(reversed(cpu.split(':'))))
samples=[]
start=time.monotonic()
for t in range(int(sys.argv[2])+1):
    if t: time.sleep(1)
    samples.append(stat())
dt=time.monotonic()-start
print('Interval %.2fs, mean CPU %.3f%%, mean RSS %.1f MiB, peak RSS %.1f MiB'%(dt,(samples[-1][1]-samples[0][1])/dt*100,sum(r for r,_ in samples)/len(samples),max(r for r,_ in samples)))
PY
