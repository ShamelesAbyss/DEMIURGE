package com.shamelessabyss.demiurge;

import android.app.ActivityManager;
import android.content.Context;
import android.os.Build;
import android.os.PowerManager;
import android.view.Display;

/**
 * Feeds real Android thermal headroom, memory pressure, and display refresh rate
 * into EIDOLITH v0.6.0 AION's AEGIS Governor (supports Efficiency, Balanced,
 * Performance, Overdrive, and AutoAdaptive hysteresis).
 */
public final class AegisTelemetryBridge {
    private final Context context;
    private final long sessionHandle;

    public AegisTelemetryBridge(Context context, long sessionHandle) {
        this.context = context.getApplicationContext();
        this.sessionHandle = sessionHandle;
    }

    public int sampleAndReport(long cpuUs, long gpuUs, Display display) {
        if (sessionHandle == 0) return 1;
        int memPermille = -1;
        ActivityManager am = (ActivityManager) context.getSystemService(Context.ACTIVITY_SERVICE);
        if (am != null) {
            ActivityManager.MemoryInfo mi = new ActivityManager.MemoryInfo();
            am.getMemoryInfo(mi);
            if (mi.totalMem > 0) {
                long used = mi.totalMem - mi.availMem;
                memPermille = (int) Math.max(0, Math.min(1000, (used * 1000L) / mi.totalMem));
            }
        }
        int thermal = -1;
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            PowerManager pm = (PowerManager) context.getSystemService(Context.POWER_SERVICE);
            if (pm != null) {
                int st = pm.getCurrentThermalStatus();
                if (st <= PowerManager.THERMAL_STATUS_NONE) thermal = 0;
                else if (st == PowerManager.THERMAL_STATUS_LIGHT) thermal = 1;
                else if (st == PowerManager.THERMAL_STATUS_MODERATE) thermal = 2;
                else if (st <= PowerManager.THERMAL_STATUS_SEVERE) thermal = 3;
                else thermal = 4;
            }
        }
        int hz = display != null ? Math.round(display.getRefreshRate()) : 60;
        long nowUs = System.nanoTime() / 1000L;
        return ApotheosisBridge.reportAegisTelemetry(sessionHandle, nowUs, memPermille, cpuUs, gpuUs, thermal, hz);
    }
}
