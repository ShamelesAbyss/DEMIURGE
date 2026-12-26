from pathlib import Path
import json
import sys
f, engine, probe_source = map(Path, sys.argv[1:])
p=f/'crates/lumen_host/Cargo.toml'
p.write_text(p.read_text()+f'eidolith = {{ path = {json.dumps(str(engine))}, default-features = false }}\n')
p=f/'crates/lumen_host/src/world_frame.rs'
s=p.read_text()
old='    surface: Option<SurfaceRegion>,\n    wildlife: Option<'
assert s.count(old)==2
i=s.index('pub struct WorldView')
s=s[:i]+s[i:].replace(old,'    surface: Option<SurfaceRegion>,\n    latest_water_tick: Option<(u64, demiurge_core::surface_dynamics::SurfaceTick)>,\n    wildlife: Option<',1)
s=s.replace('            surface: None,\n            wildlife: None,','            surface: None,\n            latest_water_tick: None,\n            wildlife: None,',1)
s=s.replace('        self.surface = prepared.surface;','        self.surface = prepared.surface;\n        self.latest_water_tick = None;',1)
a='''        surface.step(Weather::default())?;
        if let Some(wildlife) = &mut self.wildlife { wildlife.step(surface)?; }
        if let Some(camp) = &mut self.camp { camp.step(surface).ok()?; }
        self.surface_revision = revision;
        Some(())
    }
'''
b=a.replace('        surface.step(Weather::default())?;', '        let receipt = surface.step(Weather::default())?;').replace('        self.surface_revision = revision;', '        self.latest_water_tick = Some((surface.tick_count(), receipt));\n        self.surface_revision = revision;')
assert a in s
s=s.replace(a,b+'''
    pub(crate) fn latest_water_tick(&self) -> Option<(u64, &demiurge_core::surface_dynamics::SurfaceTick)> {
        self.latest_water_tick.as_ref().map(|(tick, receipt)| (*tick, receipt))
    }
''',1)
assert 'self.latest_water_tick = None;' in s
p.write_text(s)
probe=probe_source.read_text()
audit=probe[probe.index('fn audit_tick'):probe.index('\nfn fixture')]
p=f/'crates/lumen_host/src/world_ffi.rs'
s=p.read_text()+'''
use demiurge_core::{surface_dynamics::{SurfaceTick, FLUID_CAPACITY}, surface_region::REGION_TILES};
use eidolith::biosphere_v2::ConservationLedger;

'''+audit+'''

/// Staged inspector ABI: no receipt = 0, invalid or unrepresentable = -1,
/// 8 = completed. Output tick, before, rain added, rain rejected, evaporation,
/// quenching, expected water, observed water. No renderer or world ownership.
///
/// # Safety
/// Non-null view must be live and readable; out must be non-overlapping and
/// writable for eight i64 cells.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_world_last_water_audit(
    view: *const WorldView, out: *mut i64, capacity: usize,
) -> i32 {
    let Some(view) = (unsafe { view.as_ref() }) else { return -1 };
    if out.is_null() || capacity < 8 { return -1; }
    let Some((tick, receipt)) = view.latest_water_tick() else { return 0 };
    let Some((expected, observed)) = audit_tick(receipt) else { return -1 };
    let Ok(tick) = i64::try_from(tick) else { return -1 };
    let Ok(rejected) = i64::try_from(receipt.rain_rejected) else { return -1 };
    let row = [tick, receipt.water_before as i64, receipt.rain_added as i64,
        rejected, receipt.water_evaporated as i64, receipt.steam_generated as i64,
        expected, observed as i64];
    unsafe { core::ptr::copy_nonoverlapping(row.as_ptr(), out, row.len()); }
    8
}
'''
p.write_text(s)
p = f/'android/native/bridge.cpp'
s = p.read_text()
a = 'std::int32_t dm_world_clock_rate(const DmWorld*);'
assert s.count(a) == 1
s = s.replace(a, a+'\nstd::int32_t dm_world_last_water_audit(const DmWorld*, std::int64_t*, std::size_t);')
a = '    jint clockRate() const { return dm_world_clock_rate(world_); }'
assert s.count(a) == 1
s = s.replace(a, a+'\n    jint lastWaterAudit(std::int64_t* out) const { return dm_world_last_water_audit(world_, out, 8); }')
a = 'extern "C" JNIEXPORT jlong JNICALL\nJava_com_shamelessabyss_demiurge_DemiurgeActivity_prepareWorldRestore'
b = '''extern "C" JNIEXPORT jlongArray JNICALL
Java_com_shamelessabyss_demiurge_DemiurgeActivity_lastWaterAudit(
    JNIEnv* env, jclass, jlong handle, jboolean isolated) {
    std::int64_t row[8]{};
    jint count = 0;
    if (isolated != JNI_FALSE) {
        auto* host = from_handle<IsolatedWorld>(handle);
        if (host) count = host->world.lastWaterAudit(row);
    } else {
        auto* host = from_handle(handle);
        if (host) count = host->world.lastWaterAudit(row);
    }
    if (count != 8) return nullptr;
    jlong values[8]{};
    for (std::size_t i = 0; i < 8; ++i) values[i] = static_cast<jlong>(row[i]);
    auto out = env->NewLongArray(8);
    if (!out || env->ExceptionCheck()) return nullptr;
    env->SetLongArrayRegion(out, 0, 8, values);
    return env->ExceptionCheck() ? nullptr : out;
}

'''
assert s.count(a) == 1
p.write_text(s.replace(a, b+a))

j = f/'android/app/src/main/java/com/shamelessabyss/demiurge'
p = j/'DemiurgeActivity.java'
s = p.read_text()
a = '    private static native byte[] snapshotEdits(long host);'
assert s.count(a) == 1
s = s.replace(a, a+'\n    private static native long[] lastWaterAudit(long host, boolean isolated);')
a = '+ "\\n\\n" + worldEvidence.summary(width, height))'
assert s.count(a) == 1
s = s.replace(a, '+ "\\n\\n" + worldEvidence.summary(width, height)\n'
                  '                        + LabWaterAudit.text(lastWaterAudit(host, isolated)))')
p.write_text(s)
