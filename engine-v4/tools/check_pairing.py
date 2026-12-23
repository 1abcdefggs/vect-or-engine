#!/usr/bin/env python3
"""Check the pairing between the file-format spec and the engine entrypoints.

Usage:
    python3 -I check_pairing.py SPEC.json

The spec JSON has the keys: files, entrypoints, stages, engine_ignores.
Every check item prints one line "[PASS|FAIL|WARN|INFO] Cn message".
A z3 model re-encodes C1 (file coverage) and C3 (stage coverage) and
prints a sat/unsat verdict. The last line is the summary count.
Exit status is 1 when any check FAILs, otherwise 0.
"""

import json
import sys

import z3

PASS = "PASS"
FAIL = "FAIL"
WARN = "WARN"
INFO = "INFO"


class Report:
    """Collects output lines and status counts."""

    def __init__(self):
        self.lines = []
        self.counts = {PASS: 0, FAIL: 0, WARN: 0, INFO: 0}

    def add(self, status, check, message):
        self.lines.append(f"[{status}] {check} {message}")
        self.counts[status] += 1

    def text(self, line):
        self.lines.append(line)


def entrypoint_map(spec):
    """Map entrypoint id to its record."""
    return {ep["id"]: ep for ep in spec["entrypoints"]}


def requires_closure(ep_id, eps):
    """Return ids reachable from ep_id by following requires (transitively).

    The start node itself is only included if a requires cycle leads back to it.
    Unknown ids are included so that the caller can report them.
    """
    seen = set()
    stack = list(eps[ep_id]["requires"])
    while stack:
        cur = stack.pop()
        if cur in seen:
            continue
        seen.add(cur)
        if cur in eps:
            stack.extend(eps[cur]["requires"])
    return seen


def transitive_reads(ep_id, eps):
    """Files read by ep_id and by everything it requires, recursively."""
    files = set(eps[ep_id]["reads"])
    for dep in requires_closure(ep_id, eps):
        if dep in eps:
            files.update(eps[dep]["reads"])
    return files


def check_c0(spec, rep):
    """The number of files with in_package == true equals expected_package_files."""
    missing = [f.get("id", "?") for f in spec["files"] if "in_package" not in f]
    for fid in missing:
        rep.add(FAIL, "C0", f"file {fid} has no in_package key")
    package_count = sum(1 for f in spec["files"] if f.get("in_package") is True)
    expected = spec.get("expected_package_files")
    source = spec.get("source_of_file_list", "source unknown")
    status = PASS if expected == package_count and not missing else FAIL
    rep.add(status, "C0", f"package files = {package_count} (expected {expected}, {source})")


def check_c1(spec, eps, rep):
    """Every file is read by an entrypoint, or listed in engine_ignores."""
    file_ids = [f["id"] for f in spec["files"]]
    ignored = {item["file"] for item in spec["engine_ignores"]}
    readers = {}
    for ep in spec["entrypoints"]:
        for f in ep["reads"]:
            readers.setdefault(f, []).append(ep["id"])
    for ep in spec["entrypoints"]:
        for f in ep["reads"]:
            if f not in file_ids:
                rep.add(FAIL, "C1", f"entrypoint {ep['id']} reads unknown file {f}")
    for f in file_ids:
        if f in readers:
            rep.add(PASS, "C1", f"file {f} read by {', '.join(readers[f])}")
        elif f in ignored:
            rep.add(PASS, "C1", f"file {f} not read; listed in engine_ignores")
        else:
            rep.add(FAIL, "C1", f"file {f} is not read by any entrypoint and is not in engine_ignores")


def check_c2(spec, eps, rep):
    """Load entrypoints read a file; query entrypoints reach a loader."""
    for ep in spec["entrypoints"]:
        ep_id = ep["id"]
        for r in ep["requires"]:
            if r not in eps:
                rep.add(FAIL, "C2", f"entrypoint {ep_id} requires unknown entrypoint {r}")
        if ep["kind"] == "load":
            if ep["reads"]:
                rep.add(PASS, "C2", f"load {ep_id} reads {', '.join(ep['reads'])}")
            else:
                rep.add(FAIL, "C2", f"load {ep_id} reads no file")
        elif ep["kind"] == "query":
            # WHY memory: add_space, mix_rows and row_vectors work on spaces in memory (from the caller or a loader),
            # like the settings, so no one loader is required.
            if not ep["requires"] and ep["provides"] in ("settings", "memory"):
                rep.add(PASS, "C2", f"query {ep_id} exempt (empty requires, provides={ep['provides']})")
                continue
            loaders = sorted(
                d for d in requires_closure(ep_id, eps)
                if d in eps and eps[d]["kind"] == "load"
            )
            if loaders:
                rep.add(PASS, "C2", f"query {ep_id} reaches loader(s) {', '.join(loaders)}")
            else:
                rep.add(FAIL, "C2", f"query {ep_id} reaches no loader through requires")
        else:
            rep.add(FAIL, "C2", f"entrypoint {ep_id} has unknown kind {ep['kind']}")


def check_c3(spec, eps, rep):
    """Each stage has a via entrypoint, and each needed file is read through via."""
    for st in spec["stages"]:
        sid = st["id"]
        via = st["via"]
        if not via:
            rep.add(FAIL, "C3", f"stage {sid} has no entrypoint in via")
        known_via = []
        for v in via:
            if v in eps:
                known_via.append(v)
            else:
                rep.add(FAIL, "C3", f"stage {sid} via unknown entrypoint {v}")
        reach = set()
        for v in known_via:
            reach |= transitive_reads(v, eps)
        for f in st["needs"]:
            if f in reach:
                rep.add(PASS, "C3", f"stage {sid} file {f} reachable via {', '.join(known_via)}")
            else:
                rep.add(FAIL, "C3", f"stage {sid} file {f} UNREACHABLE (via: {', '.join(via) or 'none'})")


def check_c4(spec, eps, rep):
    """A file read by two or more loaders is reported as WARN (overlay case)."""
    loader_reads = {}
    for ep in spec["entrypoints"]:
        if ep["kind"] == "load":
            for f in ep["reads"]:
                loader_reads.setdefault(f, set()).add(ep["id"])
    found = False
    for f in sorted(loader_reads):
        if len(loader_reads[f]) >= 2:
            found = True
            rep.add(WARN, "C4", f"file {f} read by loaders {', '.join(sorted(loader_reads[f]))} (overlay case)")
    if not found:
        rep.add(PASS, "C4", "no file is read by two or more loaders")


def check_c5(spec, rep):
    """Two entrypoints with the same non-trivial provides value overlap."""
    groups = {}
    for ep in spec["entrypoints"]:
        p = ep["provides"]
        # WHY memory: several entry points work on the same spaces in memory by design (see check_c2), no overlap.
        if not p or p in (ep["id"], "memory"):
            continue
        groups.setdefault(p, []).append(ep["id"])
    found = False
    for p in sorted(groups):
        ids = groups[p]
        if len(ids) >= 2:
            found = True
            rep.add(FAIL, "C5", f"overlap: provides '{p}' shared by {', '.join(ids)}")
    if not found:
        rep.add(PASS, "C5", "no overlapping provides values")


def check_c6(spec, rep):
    """List provisional entrypoints as INFO."""
    provisional = [ep["id"] for ep in spec["entrypoints"] if ep["status"] == "provisional"]
    if not provisional:
        rep.add(INFO, "C6", "no provisional entrypoints")
    for ep_id in provisional:
        rep.add(INFO, "C6", f"entrypoint {ep_id} status=provisional")


def check_c7(spec, rep):
    """Every stage has at least one entrypoint in via (stage 6/7 style coverage)."""
    empty = [st["id"] for st in spec["stages"] if not st["via"]]
    if not empty:
        rep.add(PASS, "C7", "every stage has at least one via entrypoint")
    for sid in empty:
        rep.add(FAIL, "C7", f"stage {sid} has no entrypoint")


def z3_or(items):
    """z3.Or that also accepts an empty list (meaning False)."""
    items = list(items)
    return z3.Or(items) if items else z3.BoolVal(False)


def z3_model(spec, eps, rep):
    """Encode C1 and C3 as a z3 model and ask whether some item is uncovered.

    read[e,f] holds the direct reads of entrypoint e (fact).
    reads_t[e,f] is the transitive reads (closure fact over requires).
    covered[f] is C1 coverage of file f.
    cov3[s,f] is C3 coverage of stage s needing file f.
    For each goal the solver checks Not(And(all coverage facts)).
    """
    file_ids = [f["id"] for f in spec["files"]]
    ep_ids = [ep["id"] for ep in spec["entrypoints"]]
    ignored = {item["file"] for item in spec["engine_ignores"]}

    read = {}
    reads_t = {}
    for e in ep_ids:
        for f in file_ids:
            read[e, f] = z3.Bool(f"read[{e}|{f}]")
            reads_t[e, f] = z3.Bool(f"reads_t[{e}|{f}]")

    base = z3.Solver()
    for ep in spec["entrypoints"]:
        for f in file_ids:
            base.add(read[ep["id"], f] == z3.BoolVal(f in ep["reads"]))
    for e in ep_ids:
        closure = requires_closure(e, eps)
        for f in file_ids:
            via_deps = [read[d, f] for d in closure if d in eps]
            base.add(reads_t[e, f] == z3_or([read[e, f]] + via_deps))

    # C1 goal: every file has a direct reader or is ignored.
    covered = {}
    for f in file_ids:
        covered[f] = z3.Bool(f"covered[{f}]")
        base.add(covered[f] == z3_or([read[e, f] for e in ep_ids] + [z3.BoolVal(f in ignored)]))
    s1 = z3.Solver()
    s1.add(base.assertions())
    if covered:
        s1.add(z3.Not(z3.And([covered[f] for f in file_ids])))
    else:
        s1.add(z3.BoolVal(False))
    verdict1 = s1.check()
    if verdict1 == z3.unsat:
        rep.text("Z3 C1 unsat: Not(And(all files covered)) is unsatisfiable; all files covered")
    elif verdict1 == z3.sat:
        m = s1.model()
        uncovered = [f for f in file_ids if z3.is_false(m.eval(covered[f], model_completion=True))]
        rep.text(f"Z3 C1 sat: uncovered files from model: {', '.join(uncovered)}")
    else:
        rep.text(f"Z3 C1 {verdict1}")

    # C3 goal: every (stage, needed file) pair is read through the via entrypoints.
    cov3 = {}
    for st in spec["stages"]:
        for f in st["needs"]:
            key = (st["id"], f)
            cov3[key] = z3.Bool(f"cov3[{st['id']}|{f}]")
            base.add(cov3[key] == z3_or([reads_t[v, f] for v in st["via"] if v in eps]))
    s3 = z3.Solver()
    s3.add(base.assertions())
    if cov3:
        s3.add(z3.Not(z3.And(list(cov3.values()))))
    else:
        s3.add(z3.BoolVal(False))
    verdict3 = s3.check()
    if verdict3 == z3.unsat:
        rep.text("Z3 C3 unsat: Not(And(all stage/file pairs covered)) is unsatisfiable; all pairs covered")
    elif verdict3 == z3.sat:
        m = s3.model()
        uncovered = [
            f"stage {sid} file {f}"
            for (sid, f), v in cov3.items()
            if z3.is_false(m.eval(v, model_completion=True))
        ]
        rep.text(f"Z3 C3 sat: uncovered pairs from model: {'; '.join(uncovered)}")
    else:
        rep.text(f"Z3 C3 {verdict3}")


def main(argv):
    if len(argv) != 2:
        sys.stderr.write("usage: python3 -I check_pairing.py SPEC.json\n")
        return 2
    spec_path = argv[1]
    with open(spec_path, encoding="utf-8") as fh:
        spec = json.load(fh)

    eps = entrypoint_map(spec)
    rep = Report()
    rep.text(f"check_pairing: spec={spec_path} name={spec.get('name', '')}")

    check_c0(spec, rep)
    check_c1(spec, eps, rep)
    check_c2(spec, eps, rep)
    check_c3(spec, eps, rep)
    check_c4(spec, eps, rep)
    check_c5(spec, rep)
    check_c6(spec, rep)
    check_c7(spec, rep)

    rep.text("--- z3 model (C1, C3) ---")
    z3_model(spec, eps, rep)

    summary = (
        f"SUMMARY PASS={rep.counts[PASS]} FAIL={rep.counts[FAIL]} "
        f"WARN={rep.counts[WARN]} INFO={rep.counts[INFO]}"
    )
    rep.text(summary)
    sys.stdout.write("\n".join(rep.lines) + "\n")
    return 1 if rep.counts[FAIL] else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
