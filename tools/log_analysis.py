import re, sys, statistics, collections

path = sys.argv[1] if len(sys.argv) > 1 else r'E:\victory\logs\victory-nvidia-play-20261128-095006-15804.log'
ansi = re.compile(r'\x1b\[[0-9;]*m')
ts_re = re.compile(r'^(\d{4}-\d{2}-\d{2})T(\d{2}:\d{2}:\d{2})')

fps = []
room = []
hostcopies = []
texpass = []
copyback = []
templates = collections.Counter()
warns = []
commit_lines = []
first = last = None
n = 0

def sec(t):
    h, m, s = t.split(':')
    return int(h)*3600 + int(m)*60 + float(s)

with open(path, 'r', encoding='utf-8', errors='replace') as f:
    for line in f:
        n += 1
        line = ansi.sub('', line).rstrip('\n')
        m = ts_re.match(line)
        t = sec(m.group(2)) if m else None
        if t is not None:
            if first is None: first = t
            last = t
        if 'fps,' in line and 'ms/frame' in line:
            mm = re.search(r'([\d.]+) fps, ([\d.]+) ms/frame \(([\d.]+) preparing.*?([\d.]+) copying back.*?(\d+) draws/frame, dropped (\d+) without a host pipeline \((\d+) being made\) and (\d+) indirect', line)
            if mm and t is not None:
                fps.append((t, float(mm.group(1)), float(mm.group(2)), float(mm.group(3)), int(mm.group(5)), int(mm.group(6)), int(mm.group(8))))
                copyback.append((t, float(mm.group(4))))
        elif "the texture queue's room" in line:
            mm = re.search(r'room: (\d+) MB in use - (\d+) MB free in texture blocks \+ (\d+) MB kept for card copies of title buffers \+ (\d+) MB kept for render targets = (\d+) MB against a line of (\d+) MB \(([\d.]+) % of a budget of (\d+) MB\): (.*)', line)
            if mm and t is not None:
                room.append((t,)+tuple(int(mm.group(i)) for i in range(1,7))+(float(mm.group(7)),int(mm.group(8)),mm.group(9)))
        elif "host copies in the card's memory" in line:
            mm = re.search(r'memory: (\d+) copies (\d+) MB', line)
            if mm and t is not None:
                hostcopies.append((t, int(mm.group(1)), int(mm.group(2))))
        elif 'the pass over textures picked by index, in the last' in line:
            mm = re.search(r"in the last 5 seconds: (\d+) ms in all.*?(\d+) ms asking whether a host copy holds what memory holds, (\d+) ms making host copies.*?(\d+) ms making the slots' views", line)
            if mm and t is not None:
                texpass.append((t, int(mm.group(1)), int(mm.group(2)), int(mm.group(4))))
        if 'commit' in line.lower() and 'BacktraceBreakpad' not in line:
            commit_lines.append(line)
        if ' WARN' in line or 'ERROR' in line:
            warns.append(line)
        if ' INFO ' in line or ' DEBUG ' in line:
            mod = re.search(r'(victory_\w+(?:::\w+)*)', line)
            if mod:
                templates[mod.group(1)] += 1

print(f'lines={n}  duration={last-first:.0f}s')
print('\n== log volume by module ==')
for k, v in templates.most_common(12):
    print(f'  {v:8} {k}')

def stats(name, vals):
    if not vals: return
    vals = sorted(vals)
    print(f'{name}: n={len(vals)} min={vals[0]:.1f} p50={vals[len(vals)//2]:.1f} p90={vals[int(len(vals)*0.9)]:.1f} max={vals[-1]:.1f}')

if fps:
    print('\n== frame rate ==')
    stats('fps', [f[1] for f in fps])
    stats('ms/frame', [f[2] for f in fps])
    stats('preparing ms', [f[3] for f in fps])
    stats('draws/frame', [f[4] for f in fps])
    print('\n== fps over time (12 buckets) ==')
    span = (fps[-1][0]-fps[0][0]) or 1
    buckets = collections.defaultdict(list)
    for f in fps:
        b = min(11, int((f[0]-fps[0][0])/span*12))
        buckets[b].append(f)
    for b in sorted(buckets):
        g = buckets[b]
        t0 = g[0][0]-fps[0][0]
        print(f'  +{t0/60:5.1f} min  fps med {statistics.median([x[1] for x in g]):7.2f}  ms med {statistics.median([x[2] for x in g]):8.1f}  draws med {statistics.median([x[4] for x in g]):6.0f}  n={len(g)}')

if room:
    print('\n== texture queue room (GPU budget) ==')
    noroom = sum(1 for r in room if 'no room' in r[-1])
    print(f'  samples={len(room)}, "no room"={noroom}')
    for r in room[::max(1, len(room)//10)]:
        print(f'   +{r[0]-first:6.0f}s inuse={r[1]} free={r[2]} copies={r[3]} targets={r[4]} total={r[5]} line={r[6]} budget={r[7]} ({r[8]}%) {r[9]}')

if hostcopies:
    print('\n== host copies in card memory ==')
    stats('MB', [h[2] for h in hostcopies])
    print(f'  last: {hostcopies[-1]}')

if texpass:
    print('\n== texture pass CPU time per 5s ==')
    stats('total ms/5s', [t[1] for t in texpass])
    stats('host-copy check ms/5s', [t[2] for t in texpass])
    stats('make views ms/5s', [t[3] for t in texpass])

if copyback:
    stats('copy back ms/frame', [c[1] for c in copyback])

print(f'\n== warnings/errors: {len(warns)} ==')
for w in warns[:15]:
    print('  ', w[:200])

print(f'\n== commit-related lines: {len(commit_lines)} ==')
for c in commit_lines[-8:]:
    print('  ', c[:400])
