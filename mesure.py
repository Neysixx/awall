#!/usr/bin/env python3
"""Compare awall et un navigateur sur le même fond, en plein écran.

  python3 mesure.py fonds/meduse.html [--navigateur /chemin] [--secondes 10]

CPU : en % d'un coeur. RAM : PSS (la mémoire partagée est répartie, pas comptée
plusieurs fois). GPU : compteurs du noyau pour AMD et Intel, nvidia-smi pour NVIDIA.
"""
import argparse, os, re, shutil, signal, subprocess, sys, tempfile, time
from pathlib import Path

HZ = os.sysconf("SC_CLK_TCK")
ICI = Path(__file__).resolve().parent

def lire(p):
    try: return Path(p).read_text(errors="replace")
    except OSError: return ""

def stats():
    """{pid: (parent, ticks CPU, nom)}"""
    r = {}
    for d in os.listdir("/proc"):
        if d.isdigit() and (s := lire(f"/proc/{d}/stat")):
            nom = s[s.index("(") + 1:s.rindex(")")]
            f = s[s.rindex(")") + 2:].split()
            r[int(d)] = (int(f[1]), int(f[11]) + int(f[12]), nom)
    return r

def arbre(racine, st):
    pids = {racine} & set(st)
    while True:
        n = {p for p, v in st.items() if v[0] in pids} - pids
        if not n: return pids
        pids |= n

def pss(pids):
    return sum(int(m[1]) for p in pids if (m := re.search(r"^Pss:\s+(\d+)", lire(f"/proc/{p}/smaps_rollup"), re.M))) / 1024

def gpu_noyau(pids):
    """({(client, moteur): (occupé, total)}, Mo) ; un client DRM n'est compté qu'une fois.
    amdgpu et i915 donnent des ns (total = None), xe donne des cycles et leur total."""
    ns, mem = {}, {}
    for p in pids:
        try: fds = os.listdir(f"/proc/{p}/fdinfo")
        except OSError: continue
        for fd in fds:
            t = lire(f"/proc/{p}/fdinfo/{fd}")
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

def attendre(s, quoi):
    """Compte à rebours sur une ligne, pour montrer que ça avance."""
    fin = time.monotonic() + s
    while (r := fin - time.monotonic()) > 0:
        print(f"\r   {quoi} : {r:3.0f} s ", end="", flush=True); time.sleep(min(1, r))
    print("\r" + " " * 50 + "\r", end="", flush=True)

def nvidia():
    if not shutil.which("nvidia-smi"): return None
    try:
        o = subprocess.run(["nvidia-smi", "--query-gpu=utilization.gpu,memory.used,power.draw", "--format=csv,noheader,nounits"], capture_output=True, text=True, timeout=5).stdout
        def f(x):
            try: return float(x)
            except ValueError: return 0.0
        v = [f(x) for x in o.splitlines()[0].split(",")]
        return v if len(v) == 3 else None
    except (OSError, IndexError, subprocess.TimeoutExpired): return None

def mesurer(racine, secs):
    a, t0 = stats(), time.monotonic()
    pa = arbre(racine, a) if racine else set()
    g0, _ = gpu_noyau(pa)
    nv = []
    while time.monotonic() - t0 < secs:
        print(f"\r   mesure : {max(0, secs - (time.monotonic() - t0)):3.0f} s ", end="", flush=True)
        time.sleep(1)
        if (n := nvidia()): nv.append(n)
    print("\r" + " " * 50 + "\r", end="")
    b, dt = stats(), time.monotonic() - t0
    pb = arbre(racine, b) if racine else set()
    g1, vram = gpu_noyau(pb)
    cpu = lambda ps: 100 * sum(b[p][1] - (a[p][1] if p in a else 0) for p in ps if p in b) / HZ / dt
    shell = [p for p, v in b.items() if v[2] == "gnome-shell"]
    return dict(cpu=cpu(pb), shell=cpu(shell), ram=pss(pb), proc=len(pb), vram=vram, drm=bool(g1),
        gpu=gpu_pct(g0, g1, dt),
        nv=[sum(c) / len(nv) for c in zip(*nv)] if nv else None)

def lancer(cmd, secs, log):
    p = subprocess.Popen(cmd, stdout=log, stderr=log, start_new_session=True)
    try:
        attendre(6, "démarrage")
        if p.poll() is not None: return None
        return mesurer(p.pid, secs)
    finally:
        for sig in (signal.SIGTERM, signal.SIGKILL):
            try: os.killpg(p.pid, sig)
            except ProcessLookupError: break
            try: p.wait(3)
            except subprocess.TimeoutExpired: pass

def navigateur(choix, fond, profil):
    noms = [choix] if choix else ["google-chrome", "google-chrome-stable", "brave-browser", "chromium", "firefox"]
    for n in noms:
        if not (exe := shutil.which(n)): continue
        if "firefox" in n:
            snap = Path.home() / "snap/firefox/common"
            d = tempfile.mkdtemp(prefix="awall-", dir=snap if snap.is_dir() else profil)
            return n, [exe, "--no-remote", "--profile", d, "--kiosk", fond.as_uri()], d
        return n, [exe, f"--user-data-dir={profil}", "--no-first-run", "--no-default-browser-check", "--kiosk", fond.as_uri()], None
    return None

def main():
    ap = argparse.ArgumentParser(description="Compare awall et un navigateur.")
    ap.add_argument("fond", type=Path); ap.add_argument("--navigateur"); ap.add_argument("--secondes", type=int, default=10)
    o = ap.parse_args()
    fond = o.fond.resolve()
    if not fond.is_file(): sys.exit(f"Fichier introuvable : {fond}")
    exe = next((p for p in (ICI / "awall", ICI / "target/release/awall") if p.is_file()), None)
    if not exe: sys.exit("Binaire awall introuvable. Compile-le avec : cargo build --release")
    print(f"Environ {o.secondes * 3 + 20} s. Ne touche à rien pendant la mesure.\n", flush=True)
    res = []
    with tempfile.TemporaryDirectory(prefix="awall-", ignore_cleanup_errors=True) as tmp, open(ICI / "mesure.log", "w") as log:
        print("1/3 bureau au repos", flush=True); res.append(("repos", mesurer(None, o.secondes)))
        print("2/3 awall", flush=True); res.append(("awall", lancer([str(exe), str(fond), "--fullscreen"], o.secondes, log)))
        time.sleep(3)
        nav = navigateur(o.navigateur, fond, tmp)
        if nav:
            print(f"3/3 {nav[0]}", flush=True); res.append((nav[0], lancer(nav[1], o.secondes, log)))
            if nav[2]: shutil.rmtree(nav[2], ignore_errors=True)
        else: print("3/3 aucun navigateur trouvé, étape sautée")
    print()
    noms, vals = zip(*res)
    def ligne(t, f): print(f"{t:<27}" + "".join(f"{f(v) if v else 'échec':>16}" for v in vals))
    print(" " * 27 + "".join(f"{n[:15]:>16}" for n in noms))
    app = lambda f: lambda v: f(v) if v["proc"] else "-"
    ligne("CPU, % d'un coeur", app(lambda v: f"{v['cpu']:.1f}"))
    ligne("CPU de gnome-shell", lambda v: f"{v['shell']:.1f}")
    ligne("RAM (PSS), Mo", app(lambda v: f"{v['ram']:.0f}"))
    if any(v and v["drm"] for v in vals):
        ligne("GPU de l'app, %", app(lambda v: f"{v['gpu']:.1f}")); ligne("Mémoire GPU de l'app, Mo", app(lambda v: f"{v['vram']:.0f}"))
    if any(v and v["nv"] for v in vals):
        for i, t in enumerate(("GPU NVIDIA total, %", "Mémoire GPU totale, Mo", "Puissance GPU, W")):
            ligne(t, lambda v: f"{v['nv'][i]:.1f}" if v["nv"] else "-")
    if any(v is None for v in vals): print("\nUne étape a échoué, le détail est dans mesure.log")

if __name__ == "__main__":
    try: main()
    except KeyboardInterrupt: sys.exit("\nMesure interrompue.")
