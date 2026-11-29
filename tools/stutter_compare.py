"""Compare bad frame-time windows across the recent runs.

A Victory frame-rate line is one sampled window, not one frame. Percentages are
of sampled windows. The 'in-game' filter uses draws >= 1000 to remove the title
screen and loading, where fps is misleadingly high.
"""
import re, statistics
from pathlib import Path

FILES = [
    ("slot512 (evict 512 MB)", r"E:\victory\logs\victory-nvidia-play-20261129-222146-1868.log"),
    ("join256 (JOIN_LISTS=256)", r"E:\victory\logs\victory-nvidia-play-20261129-221232-16040.log"),
    ("default build - run 2", r"E:\victory\logs\victory-nvidia-play-20261129-215638-8976.log"),
    ("default build - run 1", r"E:\victory\logs\victory-nvidia-play-20261129-213726-22168.log"),
    ("joinparts+joinlists", r"E:\victory\logs\victory-nvidia-play-20261129-212516-17664.log"),
    ("repeat: mapruns+widemerge", r"E:\victory\logs\victory-nvidia-play-20261129-211123-17556.log"),
    ("wide6+widespin (reverted)", r"E:\victory\logs\victory-nvidia-play-20261129-205953-19436.log"),
    ("baseline: mapruns+widemerge", r"E:\victory\logs\victory-nvidia-play-20261129-203725-22772.log"),
    ("both reverted", r"E:\victory\logs\victory-nvidia-play-20261129-200313-16600.log"),
    ("ring removed + 80ms", r"E:\victory\logs\victory-nvidia-play-20261129-194008-23172.log"),
]
pat = re.compile(r"([\d.]+) fps, ([\d.]+) ms/frame \(([\d.]+) preparing[^;]*; ([\d.]+) on the GPU; ([\d.]+) copying back[^)]*\), (\d+) draws/frame, dropped (\d+)")

def parse(path):
    out=[]
    for line in Path(path).read_text(errors="ignore").splitlines():
        m=pat.search(line)
        if m:
            out.append(dict(fps=float(m[1]), ms=float(m[2]), prep=float(m[3]), gpu=float(m[4]), copy=float(m[5]), draws=int(m[6]), dropped=int(m[7])))
    return out

def stats(name, rows):
    if not rows:
        print(f"{name}: no rows")
        return
    ms=sorted(r["ms"] for r in rows)
    n=len(ms)
    def pct(th): return 100.0*sum(v>th for v in ms)/n
    def q(a,p): return a[min(n-1,int(n*p))]
    print(f"{name:34} n={n:3}  median fps {statistics.median(r['fps'] for r in rows):5.1f}  median {statistics.median(ms):6.1f} ms  p90 {q(ms,.9):7.1f}  p99 {q(ms,.99):8.1f}  max {ms[-1]:8.1f}")
    print(f"{'':34} >33.3ms {pct(33.3):5.1f}%  >50ms {pct(50):5.1f}%  >100ms {pct(100):5.1f}%  >200ms {pct(200):5.1f}%  >1s {pct(1000):5.1f}%  median prep {statistics.median(r['prep'] for r in rows):5.1f} copy {statistics.median(r['copy'] for r in rows):5.1f}")

for name, path in FILES:
    rows=parse(path)
    print(f"\n=== {name} ({Path(path).name}) ===")
    stats("all windows", rows)
    stats("in-game (draws>=1000)", [r for r in rows if r["draws"] >= 1000])
