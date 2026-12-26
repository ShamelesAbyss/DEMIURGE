#!/usr/bin/env bash
# Opt-in Linux host regression; no Android, APK, signing, or local save data.
set -euo pipefail
root="$(git -C "$(dirname "${BASH_SOURCE[0]}")" rev-parse --show-toplevel)"
old=136ba41f99d16ba7664c9253dd153839cdda248a
new="$(git -C "$root" rev-parse --verify "${1:-HEAD}^{commit}")"
d="$(mktemp -d "${TMPDIR:-/tmp}/demiurge-first-life-upgrade.XXXXXX")"
trap 'rm -rf -- "$d"' EXIT
mkdir "$d/old" "$d/new"
if git -C "$root" cat-file -e "${old}^{commit}" 2>/dev/null; then
    stable_repo="$root"
else
    printf 'First Life object missing; fetching the official release tag into a temporary Git repository.\n' >&2
    stable_repo="$d/released"
    git init -q "$stable_repo"
    git -C "$stable_repo" fetch --no-tags --depth=1 https://github.com/ShamelesAbyss/DEMIURGE.git refs/tags/v0.0.1:refs/tags/v0.0.1
    test "$(git -C "$stable_repo" rev-parse 'v0.0.1^{commit}')" = "$old"
fi
git -C "$stable_repo" archive "$old" | tar -x -C "$d/old"
git -C "$root" archive "$new" | tar -x -C "$d/new"
printf 'First Life baseline: %s\nCandidate: %s\n' "$old" "$new"
cat >"$d/common" <<'RS'
#[cfg(test)]
mod first_life_release_compatibility_probe {
    use super::*;
    use demiurge_core::settlement_snapshot::{restore, MAX_WORLD_SNAPSHOT_BYTES};
    use std::{env, fs, path::PathBuf};
    const W: i32 = 588;
    const H: i32 = 1174;
    fn path(name: &str) -> PathBuf { PathBuf::from(env::var_os("PROBE_DIR").unwrap()).join(name) }
    fn choose(v: *mut WorldView, id: u8) {
        let (x, y) = (0..H).rev().step_by(4).find_map(|y|
            (0..W).step_by(4).find_map(|x|
                (terrain_toolbar::hit(W,H,x as f32,y as f32)==Some(Some(id)))
                    .then_some((x as f32,y as f32)))).unwrap();
        assert_eq!(unsafe { dm_world_tap(v,W,H,x,y) },2);
    }
    fn tap(v: *mut WorldView) -> i32 {
        unsafe { dm_world_tap(v,W,H,W as f32/2.0,H as f32/2.0) }
    }
    fn save(v: *mut WorldView) -> Vec<u8> {
        let mut b=vec![0;MAX_WORLD_SNAPSHOT_BYTES];
        let used=unsafe { dm_world_snapshot(v,b.as_mut_ptr(),b.len() as i32) };
        assert!(used>4);
        b.truncate(used as usize);
        b
    }
    fn report(label: &str, b: &[u8]) {
        let mut meta=[0u8;4096];
        let size=unsafe { dm_inspect_backup(b.as_ptr(),b.len() as i32,meta.as_mut_ptr(),meta.len() as i32) };
        assert!(size>0);
        let camp=restore(b).unwrap().camp.unwrap();
        println!("{label} bytes={} {} pop={} food_stored={}",b.len(),
            std::str::from_utf8(&meta[..size as usize]).unwrap(),
            camp.population(),camp.ledger().food.stored);
    }
RS
cat >"$d/old_part" <<'RS'
    #[test]
    fn exact_upgrade_probe() {
        let v=dm_world_create();
        choose(v,terrain_toolbar::TOOL_STEP);
        assert_eq!(tap(v),3);
        choose(v,terrain_toolbar::TOOL_CAMP);
        assert_eq!(tap(v),3);
        assert_eq!(tap(v),2);
        choose(v,terrain_toolbar::TOOL_STEP);
        for _ in 0..3 { assert_eq!(tap(v),3); }
        let dry=save(v);
        assert_eq!(restore(&dry).unwrap().camp.unwrap().ledger().food.stored,12);
        choose(v,terrain_toolbar::TOOL_RAIN);
        assert_eq!(tap(v),3);
        let wet=save(v);
        assert_eq!(&wet[..4],b"DME3");
        report("release_before",&wet); fs::write(path("first-life.dme"),&wet).unwrap();
        choose(v,terrain_toolbar::TOOL_STEP);
        assert_eq!(tap(v),3);
        let next=save(v);
        assert_ne!(wet,next);
        report("release_after",&next); fs::write(path("release-after.dme"),&next).unwrap();
        unsafe { dm_world_destroy(v) };
    }
}
RS
cat >"$d/new_part" <<'RS'
    #[test]
    fn exact_upgrade_probe() {
        let v=dm_world_create();
        choose(v,terrain_toolbar::TOOL_STEP); assert_eq!(tap(v),3);
        let original=save(v);
        let incoming=fs::read(path("first-life.dme")).unwrap();
        assert_ne!(original,incoming);
        let mut invalid=incoming.clone();
        *invalid.last_mut().unwrap()^=1;
        unsafe {
            assert!(dm_prepare_world_restore(invalid.as_ptr(),invalid.len() as i32).is_null());
            assert_eq!(save(v),original);
            let mut p=dm_prepare_world_restore(incoming.as_ptr(),incoming.len() as i32);
            assert!(!p.is_null()); assert_eq!(save(v),original);
            assert_eq!(dm_finish_world_restore(v,&mut p),1); assert!(p.is_null());
            assert_eq!(dm_finish_world_restore(v,&mut p),0);
            assert_eq!(dm_world_clock_rate(v),0);
            assert_eq!(dm_world_pump(v, 60_000_000_000),0);
            assert_eq!(save(v),incoming);
            assert_eq!(save(v),incoming);
        }
        report("candidate_before",&save(v));
        choose(v,terrain_toolbar::TOOL_STEP); assert_eq!(tap(v),3);
        let next=save(v); assert_ne!(next,incoming);
        report("candidate_after",&next); fs::write(path("candidate-after.dme"),&next).unwrap();
        unsafe { dm_world_destroy(v) };
    }
}
RS

export CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_RELEASE_DEBUG=0 CARGO_INCREMENTAL=0
export PROBE_DIR="$d" TMPDIR="$d"
for source in old new; do
    cat "$d/common" "$d/${source}_part" >> "$d/$source/crates/lumen_host/src/world_ffi.rs"
    (cd "$d/$source"; CARGO_TARGET_DIR="$d/$source/target" "${CARGO:-cargo}" test --offline --locked --release -p demiurge-lumen-host exact_upgrade_probe -- --nocapture)
done
(cd "$d"
 sha256sum -c <<'FIXTURE_SHA256'
db6467a98c14b53bebd64b1495f3d58918b03086d4bf666cef2b0db7db3396cd  first-life.dme
6c206e34a60bc6f354bff7105dbc248a9a8d0b4ab6c6b9a8d0b4527ec016a0be  release-after.dme
FIXTURE_SHA256
 cmp release-after.dme candidate-after.dme
)
printf 'PASS: First Life native DME3 reopened byte-for-byte and next Step matched the release.\n'
