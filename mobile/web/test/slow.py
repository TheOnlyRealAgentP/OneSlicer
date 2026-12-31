"""Makes processes run N times slower: they work for 5 ms, then stand still for (N - 1) x 5 ms, all their threads alike.
usage: slow.py N PID...   (ends with the processes, and lets them go on when it is stopped)"""
import os, signal, sys, time
n, pids = float(sys.argv[1]), [int(p) for p in sys.argv[2:]]
on = 0.005
def send(s):
    alive = False
    for p in pids:
        try: os.kill(p, s); alive = True
        except ProcessLookupError: pass
    return alive
def stop(*_):
    send(signal.SIGCONT); sys.exit(0)
signal.signal(signal.SIGTERM, stop); signal.signal(signal.SIGINT, stop)
try: os.nice(-1)
except PermissionError: pass
while True:
    if not send(signal.SIGCONT): break
    time.sleep(on)
    send(signal.SIGSTOP)
    time.sleep(on * (n - 1))
