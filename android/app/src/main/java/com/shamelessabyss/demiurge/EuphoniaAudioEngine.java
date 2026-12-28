package com.shamelessabyss.demiurge;

import android.media.AudioAttributes;
import android.media.AudioFormat;
import android.media.AudioTrack;
import java.util.concurrent.atomic.AtomicBoolean;

/**
 * EUPHONIA — Background AudioTrack streaming thread fed by DEMIURGE's
 * zero-allocation procedural 24 kHz stereo PCM synthesizer.
 * Strictly zero blocking audio work on the Android UI thread.
 */
public final class EuphoniaAudioEngine {
    private static final int SAMPLE_RATE = 24000;
    private static final int CHUNK_FRAMES = 1024;

    private final long sessionHandle;
    private final AtomicBoolean running = new AtomicBoolean(false);
    private final AtomicBoolean paused = new AtomicBoolean(false);
    private Thread worker;

    public EuphoniaAudioEngine(long sessionHandle) {
        this.sessionHandle = sessionHandle;
    }

    public void start() {
        if (sessionHandle == 0 || !running.compareAndSet(false, true)) return;
        worker = new Thread(new Runnable() {
            @Override public void run() { loop(); }
        }, "Euphonia-Audio");
        worker.setDaemon(true);
        worker.start();
    }

    public void setPaused(boolean isPaused) {
        paused.set(isPaused);
    }

    public void setVolumes(float master, float music, float ambient, float effects, float ui, boolean muted) {
        if (sessionHandle != 0) {
            ApotheosisBridge.setAudioVolumes(sessionHandle, master, music, ambient, effects, ui, muted);
        }
    }

    public void stop() {
        running.set(false);
        Thread t = worker;
        worker = null;
        if (t != null) {
            t.interrupt();
        }
    }

    private void loop() {
        int minBuf = AudioTrack.getMinBufferSize(
                SAMPLE_RATE, AudioFormat.CHANNEL_OUT_STEREO, AudioFormat.ENCODING_PCM_16BIT);
        int bufBytes = Math.max(minBuf, CHUNK_FRAMES * 4 * 2);
        AudioTrack track = null;
        try {
            track = new AudioTrack.Builder()
                    .setAudioAttributes(new AudioAttributes.Builder()
                            .setUsage(AudioAttributes.USAGE_GAME)
                            .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
                            .build())
                    .setAudioFormat(new AudioFormat.Builder()
                            .setSampleRate(SAMPLE_RATE)
                            .setChannelMask(AudioFormat.CHANNEL_OUT_STEREO)
                            .setEncoding(AudioFormat.ENCODING_PCM_16BIT)
                            .build())
                    .setBufferSizeInBytes(bufBytes)
                    .setTransferMode(AudioTrack.MODE_STREAM)
                    .build();
            track.play();
            short[] pcm = new short[CHUNK_FRAMES * 2];
            while (running.get()) {
                if (paused.get()) {
                    Thread.sleep(60);
                    continue;
                }
                int frames = ApotheosisBridge.renderAudioPcm(sessionHandle, pcm);
                if (frames > 0) {
                    track.write(pcm, 0, frames * 2);
                } else {
                    Thread.sleep(20);
                }
            }
        } catch (Throwable ignored) {
            // Audio failure must never crash world simulation or rendering.
        } finally {
            if (track != null) {
                try {
                    track.stop();
                    track.release();
                } catch (Throwable ignored) {
                }
            }
        }
    }
}
