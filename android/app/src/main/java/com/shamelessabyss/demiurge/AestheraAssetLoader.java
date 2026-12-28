package com.shamelessabyss.demiurge;

import android.content.Context;
import android.content.res.AssetManager;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.util.Log;

import java.io.IOException;
import java.io.InputStream;

/**
 * Loads baked AESTHERA III painterly HD PNG atlases from packaged APK assets
 * and uploads them as straight-alpha RGBA8888 textures into EIDOLITH Vulkan.
 *
 * Gracefully falls back to procedural Rust synthesis when an asset is absent.
 */
public final class AestheraAssetLoader {
    private static final String TAG = "DEMIURGE-AESTHERA";
    public static final String TERRAIN_ATLAS_ASSET = "runtime/terrain_painterly_448.png";
    public static final String PAINTERLY_ATLAS_ASSET = "runtime/aesthera_painterly_2048.png";

    public static final int SLOT_TERRAIN = 0;
    public static final int SLOT_PAINTERLY_SURVEYOR = 1;
    public static final int SLOT_LINEAR_UI = 2;
    public static final int SLOT_CELESTIAL_SCENE = 3;

    private AestheraAssetLoader() {}

    /**
     * Attempts to load and upload all packaged painterly runtime atlases.
     *
     * @return bitmask of uploaded slots (bit 0 = terrain, bit 1 = painterly 2048² atlas).
     */
    public static int uploadPackagedAtlases(Context context, long hostHandle, boolean isolated) {
        if (context == null || hostHandle == 0L) {
            return 0;
        }
        AssetManager assets = context.getAssets();
        int mask = 0;
        if (uploadPngAsset(assets, TERRAIN_ATLAS_ASSET, hostHandle, isolated, SLOT_TERRAIN, 448, 420)) {
            mask |= 1;
        }
        if (uploadPngAsset(assets, PAINTERLY_ATLAS_ASSET, hostHandle, isolated, SLOT_PAINTERLY_SURVEYOR, 2048, 2048)) {
            mask |= 2;
        }
        return mask;
    }

    static int uploadPackagedForRealm(Context context, long hostHandle) {
        final AssetManager assets = context.getAssets();
        int mask = 0;
        if (uploadPngAsset(assets, TERRAIN_ATLAS_ASSET, hostHandle, false, SLOT_TERRAIN, 448, 420, true)) {
            mask |= 1;
        }
        if (uploadPngAsset(assets, PAINTERLY_ATLAS_ASSET, hostHandle, false, SLOT_PAINTERLY_SURVEYOR, 2048, 2048, true)) {
            mask |= 2;
        }
        return mask;
    }

    /**
     * Decodes a PNG asset with straight (non-premultiplied) alpha into packed RGBA8888 bytes
     * and pushes it directly into EIDOLITH's Vulkan atlas slot.
     */
    public static boolean uploadPngAsset(
            AssetManager assets,
            String assetPath,
            long hostHandle,
            boolean isolated,
            int slot,
            int expectedWidth,
            int expectedHeight) {
        return uploadPngAsset(assets, assetPath, hostHandle, isolated, slot, expectedWidth, expectedHeight, false);
    }

    private static boolean uploadPngAsset(AssetManager assets, String assetPath, long hostHandle,
            boolean isolated, int slot, int expectedWidth, int expectedHeight, boolean realm) {
        BitmapFactory.Options opts = new BitmapFactory.Options();
        opts.inPreferredConfig = Bitmap.Config.ARGB_8888;
        opts.inPremultiplied = false;
        opts.inScaled = false;
        Bitmap bmp = null;
        InputStream in = null;
        try {
            in = assets.open(assetPath);
            bmp = BitmapFactory.decodeStream(in, null, opts);
        } catch (IOException ex) {
            Log.i(TAG, "Optional asset absent (using procedural fallback): " + assetPath);
            return false;
        } finally {
            if (in != null) {
                try {
                    in.close();
                } catch (IOException ignored) {
                }
            }
        }
        if (bmp == null) {
            return false;
        }
        try {
            int w = bmp.getWidth();
            int h = bmp.getHeight();
            if ((expectedWidth > 0 && w != expectedWidth) || (expectedHeight > 0 && h != expectedHeight)) {
                Log.w(TAG, "Unexpected atlas dimensions for " + assetPath + ": " + w + "x" + h);
                return false;
            }
            int[] argb = new int[w];
            byte[] rgba = new byte[w * h * 4];
            int di = 0;
            for (int y = 0; y < h; y++) {
                bmp.getPixels(argb, 0, w, 0, y, w, 1);
                for (int p : argb) {
                    rgba[di++] = (byte) (p >>> 16);
                    rgba[di++] = (byte) (p >>> 8);
                    rgba[di++] = (byte) p;
                    rgba[di++] = (byte) (p >>> 24);
                }
            }
            boolean ok = realm
                    ? ApotheosisActivity.uploadRealmAtlas(hostHandle, slot, w, h, rgba)
                    : ApotheosisBridge.uploadRuntimeAtlas(hostHandle, isolated, slot, w, h, rgba);
            if (!ok) {
                Log.w(TAG, "Vulkan rejected runtime atlas upload for " + assetPath);
            }
            return ok;
        } finally {
            bmp.recycle();
        }
    }
}
