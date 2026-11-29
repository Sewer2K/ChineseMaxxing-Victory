"""Find the worst frame-time spikes in a Victory play log and their context."""
import re, sys
from pathlib import Path

p = Path(sys.argv[1] if len(sys.argv) > 1 else r"E:\victory\logs\victory-nvidia-play-20261129-200313-16600.log")
lines = p.read_text(errors="ignore").splitlines()
ts_re = re.compile(r"^(\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d\.\d+Z)")
frame_re = re.compile(r"([\d.]+) fps, ([\d.]+) ms/frame \(([\d.]+) preparing[^;]*; ([\d.]+) on the GPU; ([\d.]+) copying back[^)]*\), (\d+) draws/frame, dropped (\d+)")
rows=[]
for i,l in enumerate(lines):
    m=frame_re.search(l)
    if not m:
        continue
    t=ts_re.match(l)
    rows.append(dict(i=i, ts=t[1] if t else "", fps=float(m[1]), ms=float(m[2]), prep=float(m[3]), gpu=float(m[4]), copy=float(m[5]), draws=int(m[6]), dropped=int(m[7])))
rows.sort(key=lambda r:-r["ms"])
print(f"{p.name}: {len(rows)} frame lines")
print("worst 15 frames:")
for r in rows[:15]:
    print(f" {r['ts']} line {r['i']}: {r['ms']:.0f} ms ({r['fps']:.1f} fps) prep {r['prep']:.0f} gpu {r['gpu']:.0f} copy {r['copy']:.0f} draws {r['draws']} dropped {r['dropped']}")
for r in rows[:5]:
    print(f"\n=== context around line {r['i']} ({r['ms']:.0f} ms) ===")
    for j in range(max(0,r['i']-8), min(len(lines), r['i']+3)):
        mark=" >>>" if j==r['i'] else "    "
        s=lines[j]
        print(f"{mark} {s[:240]}")
