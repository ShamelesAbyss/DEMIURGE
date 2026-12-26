#!/usr/bin/env python3
"""Stage one downstream C++ change against the exact clean pinned LUMEN II tree."""
import hashlib
import json
import subprocess
import sys
from pathlib import Path

PIN = "df648a1e032a4903f7773ceb5f142f5d1baca695"
PATCH_SHA = "b22238eb04ddabe6905ff42b76dfa36e5c7f459c0b44ef4e75dca7bc506f2f85"
CPP_BEFORE_AFTER = {
    "eidolith_lumen_vk.cpp": (
        "534aa351c4410a64b00e15f2df96d0a3e164ddaddbaa5b76d32b77d55dfb6212",
        "5b465deb662cafe33c9c394de03053c07838cf42afdb2dfc018471d52e3b0341"),
    "eidolith_lumen_budget.hpp": (
        "d66504de0db2273f7650cf7f69ee28e72eb7ae35f23775e31c88722d0c02e4ce",
        "dd253cd31730e0ca272636caf9a5161245b9cec45650c7e582e0d91cdbf109f4"),
}
SHADERS = {
    "lumen_quad_frag_spv.hpp": "1c99fa2d6d42303a7532a9d55ac2aaf7086b9386df2a26e96aea5a66ac25dee9",
    "lumen_quad_vert_spv.hpp": "1627a11a4a9dc9e52f0ed4a6d53e0f9bd61d646ca3437a6fe2928b6148b661c0",
}

def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def stage(upstream, fresh, patch, receipt):
    def git(*args):
        return subprocess.check_output(["git", "-C", str(upstream), *args])
    if git("rev-parse", "HEAD").decode().strip() != PIN or git("status", "--porcelain", "--untracked-files=all"):
        raise ValueError("upstream must be clean and exactly match the pinned commit")
    if sha(patch) != PATCH_SHA:
        raise ValueError("downstream patch digest mismatch")
    fresh.mkdir()
    tar = git("archive", "--format=tar", PIN, "native/lumen")
    subprocess.run(["tar", "-xf", "-", "-C", str(fresh)], input=tar, check=True)
    lumen = fresh / "native" / "lumen"
    inventory = lambda: {str(p.relative_to(lumen)): sha(p) for p in lumen.rglob("*") if p.is_file()}
    before = inventory()
    for key, expected in {**SHADERS, **{k:v[0] for k,v in CPP_BEFORE_AFTER.items()}}.items():
        if before.get(key) != expected:
            raise ValueError(f"unexpected pinned preimage: {key}")
    result = subprocess.run(["patch", "--batch", "--forward", "--fuzz=0", "-p1",
                             "-d", str(fresh), "-i", str(patch.resolve())],
                            check=True, capture_output=True, text=True)
    if "offset" in result.stdout or "fuzz" in result.stdout:
        raise ValueError("downstream patch had a non-exact hunk placement")
    after = inventory()
    expected = {**before, **{name: pair[1] for name,pair in CPP_BEFORE_AFTER.items()}}
    if after != expected:
        raise ValueError("unexpected patched file changes")
    receipt.write_text(json.dumps({
        "schema": "demiurge.lumen-downstream-patch.v1", "upstream_commit": PIN,
        "application": "git archive, exact digest-pinned inputs; zero-fuzz bounded patch; exact digest-pinned outputs",
        "patch_file": patch.name, "patch_sha256": PATCH_SHA,
        "cpp_inputs_sha256": {n:v[0] for n,v in CPP_BEFORE_AFTER.items()},
        "cpp_outputs_sha256": {n:v[1] for n,v in CPP_BEFORE_AFTER.items()},
        "unchanged_shader_headers_sha256": SHADERS,
    }, sort_keys=True, indent=2)+"\n")

if __name__ == "__main__":
    if len(sys.argv) != 5:
        sys.exit(f"usage: {sys.argv[0]} UPSTREAM FRESH_STAGE PATCH RECEIPT")
    try:
        stage(*(Path(arg) for arg in sys.argv[1:]))
    except (OSError, subprocess.SubprocessError, ValueError) as exc:
        sys.exit(f"stage-lumen-particle: {exc}")
