"""Compare only settled boating windows (skip the first minutes/area transitions)."""
import re, statistics
from pathlib import Path

RUNS = [
    ("slot512 (settled)", r"E:\victory\logs\victory-nvidia-play-20261129-222146-1868.log", "2026-11-29T22:26"),
    ("default run 2 (settled)", r"E:\victory\logs\victory-nvidia-play-20261129-215638-8976.log", "2026-11-29T22:01"),
    ("default run 1 (settled)", r"E:\victory\logs\victory-nvidia-play-20261129-213726-22168.log", "2026-11-29T21:48"),
]
pat = re.compile(r"^([\d-]+T[\d:]+)\.\d+Z.*?([\d.]+) fps, ([\d.]+) ms/frame \(([\d.]+) preparing[^;]*; ([\d.]+) on the GPU; ([\d.]+) copying back[^)]*\), (\d+) draws/frame, dropped (\d+)")

for name, path, start in RUNS:
    rows = []
    for line in Path(path).read_text(errors="ignore").splitlines():
        m = pat.search(line)
        if m and m[1] >= start and int(m[7]) >= 1000:
            rows.append(dict(fps=float(m[2]), ms=float(m[3]), prep=float(m[4]), gpu=float(m[5]), copy=float(m[6]), draws=int(m[7])))
    if not rows:
        continue
    ms = sorted(r["ms"] for r in rows)
    n = len(ms)
    pct = lambda th: 100.0 * sum(v > th for v in ms) / n
    print(f"{name:26} n={n:3} med fps {statistics.median(r['fps'] for r in rows):5.1f}  med {statistics.median(ms):5.1f} ms  "
          f"prep {statistics.median(r['prep'] for r in rows):5.1f}  copy {statistics.median(r['copy'] for r in rows):4.1f}  "
          f"draws {statistics.median(r['draws'] for r in rows):6.0f}  "
          f">100 {pct(100):5.1f}%  >200 {pct(200):4.1f}%  max {ms[-1]:6.1f}")
