"""Generate C# references for non-SS score parity tests (all modes).

The SS gates (gen_ext_refs.py) and the lazer accuracy gate (gen_ext_acc_refs.py)
never exercise most paths that only plays with misses and imperfect hits reach.
This script simulates such plays with the C# PerformanceCalculator and records
the hit results it used next to the resulting attributes.

Two kinds of plays are generated:

  - "stats" plays pin every hit result; rosu-pp is given the same hit results.
  - "acc" plays only pin accuracy, misses and (sometimes) combo; rosu-pp has to
    generate the remaining hit results itself, and the test also checks that
    they equal the ones the C# CLI generated.

Variants (`<variant>` argument):

  - osu        lazer plays (accuracy input only, stats are covered by gen_ext_acc_refs.py)
  - osu_stable osu!stable plays (Classic mod, legacy total score)
  - taiko, catch, mania, mania_stable (Classic mod)

Consumed by tests/performance.rs::ext_score_<variant>.

Usage:
    python gen_ext_score_refs.py <variant> <manifest.txt> <out.rs>
"""
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CLI_DIR = ROOT.parent / "osu-tools" / "PerformanceCalculator"

# Same 7 mod combos as gen_ext_refs.py: (label, legacy mod bits, CLI -m args)
COMBOS = [
    ("NM", 0, ""),
    ("HR", 16, "hr"),
    ("DT", 64, "dt"),
    ("HD", 8, "hd"),
    ("FL", 1024, "fl"),
    ("HD_EZ", 8 | 2, "hd ez"),
    ("HD_FL", 8 | 1024, "hd fl"),
]

# variant -> (CLI ruleset, lazer, extra CLI mods)
VARIANTS = {
    "osu": ("osu", True, []),
    "osu_stable": ("osu", False, ["-m", "cl"]),
    "taiko": ("taiko", True, []),
    "catch": ("catch", True, []),
    "mania": ("mania", True, []),
    "mania_stable": ("mania", False, ["-m", "cl"]),
}


def run_cli(args):
    dll = next((CLI_DIR / "bin" / "Debug").glob("net*/PerformanceCalculator.dll"))
    cmd = ["dotnet", str(dll)] + args + ["-j"]
    r = subprocess.run(cmd, cwd=CLI_DIR, capture_output=True, text=True)
    if r.returncode != 0:
        raise RuntimeError(f"CLI failed for {args}: {r.stderr.strip()[:500]}")
    try:
        return json.loads(r.stdout)
    except json.JSONDecodeError:
        raise RuntimeError(f"CLI returned no JSON for {args}: {r.stdout.strip()[:500]}")


def mod_args(mods: str):
    out = []
    for mod in mods.split():
        out += ["-m", mod]
    return out


def acc_profiles(n_objects, combo, with_combo=True):
    pct = lambda p: max(1, round(n_objects * p))

    # Without `--combo`, the CLI assumes a full combo even with misses, which
    # is impossible; mostly give the highest combo that is possible instead.
    def play(acc, misses, combo_portion=None, cli_default_combo=False):
        args = ["-a", str(acc)] + (["-X", str(misses)] if misses else [])
        if with_combo and not cli_default_combo:
            max_combo = combo(1.0)
            c = combo(combo_portion) if combo_portion else max_combo - misses
            args += ["--combo", str(max(c, 0))]
        return args

    return [
        ("acc99", play(99, 0)),
        ("acc95_misses", play(95, pct(0.01))),
        ("acc90_misses_combo", play(90, pct(0.03), 0.5)),
        ("acc80_misses", play(80, pct(0.05))),
        # The CLI's default: full combo despite misses
        ("acc95_misses_full_combo", play(95, pct(0.02), cli_default_combo=True)),
    ]


def profiles(variant: str, diff: dict, ss_stats: dict):
    """Plays relative to the map's size: (label, kind, extra CLI args)."""
    n_objects = sum(v for k, v in ss_stats.items() if k in ("great", "perfect", "ok", "meh", "miss", "good"))
    max_combo = int(diff["max_combo"])
    pct = lambda p: max(1, round(n_objects * p))
    combo = lambda p: max(1, round(max_combo * p))
    with_combo = not variant.startswith("mania")
    acc = [(label, "acc", args) for label, args in acc_profiles(n_objects, combo, with_combo)]

    if variant == "osu":
        return acc

    if variant == "osu_stable":
        legacy = lambda p: max(1, round(diff["maximum_legacy_combo_score"] * p))
        return [
            # Many misses, score based miss count active
            ("misses", "stats", ["-X", str(pct(0.03)), "--goods", str(pct(0.05)), "--mehs", str(pct(0.01)),
                                 "--combo", str(combo(0.3)), "-l", str(legacy(0.35))]),
            # No misses but combo lost: slider breaks
            ("breaks", "stats", ["--goods", str(pct(0.04)), "--mehs", str(pct(0.005)),
                                 "--combo", str(combo(0.6)), "-l", str(legacy(0.6))]),
            # No legacy total score: combo based miss count
            ("combo_based", "stats", ["-X", str(pct(0.08)), "--goods", str(pct(0.1)),
                                      "--combo", str(combo(0.15))]),
        ] + acc

    if variant == "taiko":
        return [
            ("misses", "stats", ["-X", str(pct(0.02)), "--goods", str(pct(0.05)), "--combo", str(combo(0.4))]),
            ("goods", "stats", ["--goods", str(pct(0.12))]),
            ("many_misses", "stats", ["-X", str(pct(0.1)), "--goods", str(pct(0.03)), "--combo", str(combo(0.1))]),
        ] + acc

    if variant == "catch":
        droplets = ss_stats.get("large_tick_hit", 0)
        tiny = ss_stats.get("small_tick_hit", 0)
        return [
            ("misses", "stats", ["-X", str(pct(0.02)), "--droplets", str(round(droplets * 0.9)),
                                 "--tiny-droplets", str(round(tiny * 0.8)), "--combo", str(combo(0.4))]),
            ("tiny_misses", "stats", ["--tiny-droplets", str(round(tiny * 0.5))]),
            ("many_misses", "stats", ["-X", str(pct(0.1)), "--droplets", str(round(droplets * 0.7)),
                                      "--tiny-droplets", str(round(tiny * 0.95)), "--combo", str(combo(0.1))]),
        ] + acc

    # mania
    return [
        ("mixed", "stats", ["-X", str(pct(0.01)), "--greats", str(pct(0.1)), "--goods", str(pct(0.03)),
                            "--oks", str(pct(0.01)), "--mehs", str(pct(0.005))]),
        ("greats", "stats", ["--greats", str(pct(0.3))]),
        ("many_misses", "stats", ["-X", str(pct(0.08)), "--greats", str(pct(0.2)), "--goods", str(pct(0.1)),
                                  "--oks", str(pct(0.05)), "--mehs", str(pct(0.02))]),
    ] + acc


def _f(v) -> str:
    return repr(float(v))


def main() -> None:
    variant = sys.argv[1]
    mode, lazer, extra_mods = VARIANTS[variant]
    const_name = f"EXT_SCORE_REFS_{variant.upper()}"
    manifest = Path(sys.argv[2])
    out = Path(sys.argv[3])

    maps = []
    for line in manifest.read_text(encoding="utf-8").splitlines():
        line = line.strip()
        if line and not line.startswith("#"):
            maps.append(Path(line.split()[0]))

    lines = [
        "// GENERATED by scripts/gen_ext_score_refs.py - do not edit by hand.",
        f"// C# refs via `PerformanceCalculator simulate {mode} <map> -m <mods> <play> -j`.",
        f"// Consumed by tests/performance.rs::ext_score_{variant}.",
        "",
        f"pub const {const_name}: &[ExtScoreRef] = &[",
    ]

    for beatmap in maps:
        rel = beatmap.resolve().relative_to(ROOT.resolve()).as_posix()
        path = str(beatmap.resolve())
        for cname, flag, mods in COMBOS:
            ss = run_cli(["simulate", mode, path] + mod_args(mods) + extra_mods)

            for pname, kind, extra in profiles(variant, ss["difficulty_attributes"], ss["score"]["statistics"]):
                data = run_cli(["simulate", mode, path] + mod_args(mods) + extra_mods + extra)
                score = data["score"]

                # The CLI generates negative hit results for unreachable accuracies; such plays are impossible.
                if any(v < 0 for v in score["statistics"].values()):
                    continue

                stats = ", ".join(f'("{k}", {v})' for k, v in sorted(score["statistics"].items()))
                legacy = score.get("legacy_total_score")
                perf = data["performance_attributes"]
                perf_fields = ", ".join(
                    f'("{k}", {"None" if v is None else "Some(" + json.dumps(_f(v)) + ")"})'
                    for k, v in sorted(perf.items())
                )
                if kind == "acc":
                    a = extra[extra.index("-a") + 1]
                    acc_field = f"Some({float(a)!r})"
                else:
                    acc_field = "None"
                # mania performance does not depend on combo
                combo_given = mode != "mania"
                lines.append(f"    // {beatmap.name} {cname} {pname}")
                lines.append(
                    f"    ExtScoreRef {{ mods: {flag}, path: {json.dumps(rel)}, lazer: {str(lazer).lower()}, "
                    f"accuracy: {acc_field}, combo: {'Some(' + str(score['combo']) + ')' if combo_given else 'None'}, "
                    f"stats: &[{stats}], "
                    f"legacy_total_score: {'None' if not legacy else f'Some({legacy})'}, "
                    f"performance: &[{perf_fields}] }},"
                )
            print(f"{beatmap.name} {cname}", file=sys.stderr, flush=True)

    lines.append("];")
    out.write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")
    print(f"wrote {out} for {len(maps)} map(s)")


if __name__ == "__main__":
    main()
