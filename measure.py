#!/usr/bin/env python3
"""Compares awall and a browser on the same wallpaper, in full screen.

  python3 measure.py walls/jellyfish.html [--browser /path] [--seconds 10]

CPU: % of one core. RAM: PSS (shared memory is split, not counted several
times). GPU: kernel counters (AMD and Intel).
"""
import argparse, os, re, shutil, signal, subprocess, sys, tempfile, time
from pathlib import Path

HZ = os.sysconf("SC_CLK_TCK")
HERE = Path(__file__).resolve().parent

def read(p):
    try: return Path(p).read_text(errors="replace")
    except OSError: return ""

def stats():
    """{pid: (parent, CPU ticks, name)}"""
    r = {}
    for d in os.listdir("/proc"):
        if d.isdigit() and (s := read(f"/proc/{d}/stat")):
            name = s[s.index("(") + 1:s.rindex(")")]
            f = s[s.rindex(")") + 2:].split()
            r[int(d)] = (int(f[1]), int(f[11]) + int(f[12]), name)
    return r

def tree(root, st):
    pids = {root} & set(st)
    while True:
        n = {p for p, v in st.items() if v[0] in pids} - pids
        if not n: return pids
        pids |= n

def pss(pids):
    return sum(int(m[1]) for p in pids if (m := re.search(r"^Pss:\s+(\d+)", read(f"/proc/{p}/smaps_rollup"), re.M))) / 1024

def kernel_gpu(pids):
    """({(client, engine): (busy, total)}, MB); a DRM client is counted only once.
    amdgpu and i915 give ns (total = None), xe gives cycles and their total."""
    ns, mem = {}, {}
    for p in pids:
        try: fds = os.listdir(f"/proc/{p}/fdinfo")
        except OSError: continue
        for fd in fds:
            t = read(f"/proc/{p}/fdinfo/{fd}")
            c = re.search(r"^drm-client-id:\s*(\S+)", t, re.M)
            if not c: continue
            c = (re.search(r"^drm-pdev:\s*(\S+)", t, re.M) or [0, ""])[1], c[1]
            for m in re.finditer(r"^drm-engine-(?!capacity)(\S+):\s*(\d+) ns", t, re.M): ns[c, m[1]] = int(m[2]), None
            tot = dict(re.findall(r"^drm-total-cycles-(\S+):\s*(\d+)", t, re.M))
            for m in re.finditer(r"^drm-cycles-(\S+):\s*(\d+)", t, re.M):
                if m[1] in tot: ns[c, m[1]] = int(m[2]), int(tot[m[1]])
            res = re.findall(r"^drm-resident-\S+:\s*(\d+) (KiB|MiB)", t, re.M) or re.findall(r"^drm-memory-\S+:\s*(\d+) (KiB|MiB)", t, re.M)
            mem[c] = sum(int(v) / (1024 if u == "KiB" else 1) for v, u in res)
    return ns, sum(mem.values())

def gpu_pct(g0, g1, dt):
    s = 0.0
    for k, (v, tot) in g1.items():
        if tot is None: s += (v - g0.get(k, (0, 0))[0]) / 1e7 / dt
        elif k in g0 and tot > g0[k][1]: s += 100 * (v - g0[k][0]) / (tot - g0[k][1])
    return s

def wait(s, what):
    """Countdown on one line, to show progress."""
    end = time.monotonic() + s
    while (r := end - time.monotonic()) > 0:
        print(f"\r   {what}: {r:3.0f} s ", end="", flush=True); time.sleep(min(1, r))
    print("\r" + " " * 50 + "\r", end="", flush=True)

def measure(root, secs):
    a, t0 = stats(), time.monotonic()
    pa = tree(root, a) if root else set()
    g0, _ = kernel_gpu(pa)
    while time.monotonic() - t0 < secs:
        print(f"\r   measuring: {max(0, secs - (time.monotonic() - t0)):3.0f} s ", end="", flush=True)
        time.sleep(1)
    print("\r" + " " * 50 + "\r", end="")
    b, dt = stats(), time.monotonic() - t0
    pb = tree(root, b) if root else set()
    g1, vram = kernel_gpu(pb)
    cpu = lambda ps: 100 * sum(b[p][1] - (a[p][1] if p in a else 0) for p in ps if p in b) / HZ / dt
    shell = [p for p, v in b.items() if v[2] == "gnome-shell"]
    return dict(cpu=cpu(pb), shell=cpu(shell), ram=pss(pb), proc=len(pb), vram=vram, drm=bool(g1),
        gpu=gpu_pct(g0, g1, dt))

def launch(cmd, secs, log):
    p = subprocess.Popen(cmd, stdout=log, stderr=log, start_new_session=True)
    try:
        wait(6, "starting")
        if p.poll() is not None: return None
        return measure(p.pid, secs)
    finally:
        for sig in (signal.SIGTERM, signal.SIGKILL):
            try: os.killpg(p.pid, sig)
            except ProcessLookupError: break
            try: p.wait(3)
            except subprocess.TimeoutExpired: pass

def browser(choice, wall, profile):
    names = [choice] if choice else ["google-chrome", "google-chrome-stable", "brave-browser", "chromium", "firefox"]
    for n in names:
        if not (exe := shutil.which(n)): continue
        if "firefox" in n:
            snap = Path.home() / "snap/firefox/common"
            d = tempfile.mkdtemp(prefix="awall-", dir=snap if snap.is_dir() else profile)
            return n, [exe, "--no-remote", "--profile", d, "--kiosk", wall.as_uri()], d
        return n, [exe, f"--user-data-dir={profile}", "--no-first-run", "--no-default-browser-check", "--kiosk", wall.as_uri()], None
    return None

def main():
    ap = argparse.ArgumentParser(description="Compares awall and a browser.")
    ap.add_argument("wall", type=Path); ap.add_argument("--browser"); ap.add_argument("--seconds", type=int, default=10)
    o = ap.parse_args()
    wall = o.wall.resolve()
    if not wall.is_file(): sys.exit(f"File not found: {wall}")
    exe = HERE / "target/release/awall"
    if not exe.is_file(): sys.exit("awall binary not found. Build it with: cargo build --release")
    print(f"About {o.seconds * 3 + 20} s. Do not touch anything while it runs.\n", flush=True)
    res = []
    with tempfile.TemporaryDirectory(prefix="awall-", ignore_cleanup_errors=True) as tmp, open(HERE / "measure.log", "w") as log:
        print("1/3 idle desktop", flush=True); res.append(("idle", measure(None, o.seconds)))
        print("2/3 awall", flush=True); res.append(("awall", launch([str(exe), str(wall), "--fullscreen"], o.seconds, log)))
        time.sleep(3)
        found = browser(o.browser, wall, tmp)
        if found:
            print(f"3/3 {found[0]}", flush=True); res.append((found[0], launch(found[1], o.seconds, log)))
            if found[2]: shutil.rmtree(found[2], ignore_errors=True)
        else: print("3/3 no browser found, step skipped")
    print()
    names, vals = zip(*res)
    def row(t, f): print(f"{t:<27}" + "".join(f"{f(v) if v else 'failed':>16}" for v in vals))
    print(" " * 27 + "".join(f"{n[:15]:>16}" for n in names))
    app = lambda f: lambda v: f(v) if v["proc"] else "-"
    row("CPU, % of one core", app(lambda v: f"{v['cpu']:.1f}"))
    row("gnome-shell CPU", lambda v: f"{v['shell']:.1f}")
    row("RAM (PSS), MB", app(lambda v: f"{v['ram']:.0f}"))
    if any(v and v["drm"] for v in vals):
        row("App GPU, %", app(lambda v: f"{v['gpu']:.1f}")); row("App GPU memory, MB", app(lambda v: f"{v['vram']:.0f}"))
    if any(v is None for v in vals): print("\nA step failed, see measure.log")

if __name__ == "__main__":
    try: main()
    except KeyboardInterrupt: sys.exit("\nMeasurement interrupted.")
