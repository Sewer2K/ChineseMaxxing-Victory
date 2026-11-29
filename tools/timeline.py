"""Per-minute frame-time breakdown, to separate boating from other segments."""
import re, statistics, sys
from pathlib import Path

pat = re.compile(r"^([\d-]+T[\d:]+)\.\d+Z.*?([\d.]+) fps, ([\d.]+) ms/frame \(([\d.]+) preparing[^;]*; ([\d.]+) on the GPU; ([\d.]+) copying back[^)]*\), (\d+) draws/frame, dropped (\d+)")

for path in sys.argv[1:]:
    buckets = {}
    for line in Path(path).read_text(errors="ignore").splitlines():
        m = pat.search(line)
        if not m:
            continue
        minute = m[1][:16]
        draws = int(m[7])
        if draws < 1000:
            continue
        buckets.setdefault(minute, []).append((float(m[2]), float(m[3]), float(m[4]), float(m[5]), float(m[6])))
    print(f"\n=== {Path(path).name} ===")
    print(f"{'minute':20} {'n':>3} {'med fps':>8} {'med ms':>8} {'med prep':>9} {'med gpu':>8} {'med copy':>9} {'max ms':>8}")
    for minute in sorted(buckets):
        rows = buckets[minute]
        n = len(rows)
        meds = [statistics.median(r[i] for r in rows) for i in range(5)]
        print(f"{minute:20} {n:3} {meds[0]:8.1f} {meds[1]:8.1f} {meds[2]:9.1f} {meds[3]:8.1f} {meds[4]:9.1f} {max(r[1] for r in rows):8.1f}")
