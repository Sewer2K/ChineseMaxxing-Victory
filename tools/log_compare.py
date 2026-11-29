"""Compare frame lines from two Victory play logs."""
import re, statistics, sys
from pathlib import Path

files = [Path(x) for x in sys.argv[1:]] or [
    Path(r"E:\victory\logs\victory-nvidia-play-20261129-192822-1460.log"),
    Path(r"E:\victory\logs\victory-nvidia-play-20261129-194008-23172.log"),
]
pat = re.compile(r"([\d.]+) fps, ([\d.]+) ms/frame \(([\d.]+) preparing[^;]*; ([\d.]+) on the GPU; ([\d.]+) copying back[^)]*\), (\d+) draws/frame, dropped (\d+)")

def line_fields(line):
    m = pat.search(line)
    if not m:
        return None
    return dict(fps=float(m[1]), ms=float(m[2]), prep=float(m[3]), gpu=float(m[4]), copy=float(m[5]), draws=int(m[6]), dropped=int(m[7]))

for p in files:
    if not p.exists():
        print(f"missing {p}")
        continue
    rows = [x for x in (line_fields(l) for l in p.read_text(errors="ignore").splitlines()) if x]
    if not rows:
        print(f"{p.name}: no frame lines")
        continue
    ms = sorted(x["ms"] for x in rows)
    fps = sorted(x["fps"] for x in rows)
    def pct(a, q):
        return a[min(len(a) - 1, int(len(a) * q))]
    print(f"\n=== {p.name} ({len(rows)} frame lines) ===")
    print(f"fps  median {statistics.median(fps):.1f}  p10 {pct(fps,.1):.1f}  p90 {pct(fps,.9):.1f}  min {fps[0]:.1f}  max {fps[-1]:.1f}")
    print(f"ms   median {statistics.median(ms):.1f}  p90 {pct(ms,.9):.1f}  p99 {pct(ms,.99):.1f}  max {ms[-1]:.1f}")
    print(f"prep median {statistics.median(x['prep'] for x in rows):.1f}  gpu median {statistics.median(x['gpu'] for x in rows):.1f}  copy median {statistics.median(x['copy'] for x in rows):.1f}")
    print(f"draws median {statistics.median(x['draws'] for x in rows):.0f}  dropped median {statistics.median(x['dropped'] for x in rows):.0f}")
    print(f"frames >33.3ms {sum(v > 33.3 for v in ms)}/{len(ms)}  >100ms {sum(v > 100 for v in ms)}  >200ms {sum(v > 200 for v in ms)}")
    print("last 12 fps:", ", ".join(f"{x['fps']:.1f}" for x in rows[-12:]))
