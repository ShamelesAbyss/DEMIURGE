package com.shamelessabyss.demiurge;

import android.content.Context;
import android.media.AudioAttributes;
import android.media.AudioFocusRequest;
import android.media.AudioFormat;
import android.media.AudioManager;
import android.media.AudioTrack;
import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import android.util.Log;

/** Foreground-only short cascade sound; no world handles, worker thread or music. */
final class RealmCascadeAudio {
    static final int SAMPLE_RATE = 24_000;
    static final int SAMPLE_COUNT = 16_128;
    private static final long CLIP_MS = 336L;
    private static final String TAG = "DEMIURGE-RIVER-AUDIO";
    private final Handler ui = new Handler(Looper.getMainLooper());
    private final AudioManager manager;
    private final RiverCueGate gate = new RiverCueGate();
    private final AudioAttributes attributes = new AudioAttributes.Builder()
            .setUsage(AudioAttributes.USAGE_GAME)
            .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
            .build();

    private AudioTrack track;
    private AudioFocusRequest focus;
    private short[] samples;
    private int focusGeneration;
    private boolean startedPlaying, sampleRequested;
    private final Runnable finishCue = new Runnable() {
        @Override public void run() { endCue(false); }
    };

    RealmCascadeAudio(Context context, boolean enabled) {
        manager = context.getSystemService(AudioManager.class);
        gate.setEnabled(enabled);
    }

    boolean enabled() { return gate.enabled; }

    void setEnabled(boolean enabled) {
        gate.setEnabled(enabled);
        if (!enabled) {
            endCue(true);
            samples = null;
            sampleRequested = false;
        }
    }

    void setAudible(boolean audible) {
        gate.setAudible(audible);
        if (!audible) endCue(true);
    }

    boolean beginAcceptedStep(long stepId) {
        return manager != null && gate.consider(stepId, SystemClock.elapsedRealtime());
    }

    boolean needsSample() {
        if (sampleRequested) return false;
        sampleRequested = true;
        return true;
    }

    void play(short[] firstSampleOrNull) {
        if (!gate.enabled || !gate.audible || manager == null) return;
        if (samples == null) {
            if (firstSampleOrNull == null || firstSampleOrNull.length != SAMPLE_COUNT) return;
            samples = firstSampleOrNull;
        }
        if (focus != null || startedPlaying) return;
        final int generation = ++focusGeneration;
        final AudioFocusRequest requested = new AudioFocusRequest.Builder(
                AudioManager.AUDIOFOCUS_GAIN_TRANSIENT_MAY_DUCK)
                .setAudioAttributes(attributes)
                .setAcceptsDelayedFocusGain(false)
                .setWillPauseWhenDucked(true)
                .setOnAudioFocusChangeListener(new AudioManager.OnAudioFocusChangeListener() {
                    @Override public void onAudioFocusChange(int change) {
                        if (generation == focusGeneration && change < 0) {
                            gate.backoff(SystemClock.elapsedRealtime());
                            endCue(true);
                        }
                        // Regaining focus never replays an old cue.
                    }
                }, ui).build();
        try {
            if (manager.requestAudioFocus(requested) != AudioManager.AUDIOFOCUS_REQUEST_GRANTED) {
                gate.backoff(SystemClock.elapsedRealtime());
                return;
            }
            focus = requested;
            if (track == null) {
                track = new AudioTrack.Builder()
                        .setAudioAttributes(attributes)
                        .setAudioFormat(new AudioFormat.Builder()
                                .setEncoding(AudioFormat.ENCODING_PCM_16BIT)
                                .setSampleRate(SAMPLE_RATE)
                                .setChannelMask(AudioFormat.CHANNEL_OUT_STEREO).build())
                        .setTransferMode(AudioTrack.MODE_STATIC)
                        .setBufferSizeInBytes(SAMPLE_COUNT * 2)
                        .build();
                final int beforeWrite = track.getState();
                if ((beforeWrite != AudioTrack.STATE_NO_STATIC_DATA
                        && beforeWrite != AudioTrack.STATE_INITIALIZED)
                        || track.write(samples, 0, SAMPLE_COUNT) != SAMPLE_COUNT
                        || track.getState() != AudioTrack.STATE_INITIALIZED) {
                    endCue(true);
                    return;
                }
                track.setVolume(0.30f);
            }
            if (track.setPlaybackHeadPosition(0) != AudioTrack.SUCCESS) {
                endCue(true);
                return;
            }
            track.play();
            startedPlaying = true;
            ui.postDelayed(finishCue, CLIP_MS + 25L);
        } catch (RuntimeException failure) {
            Log.w(TAG, "Cascade sound unavailable", failure);
            gate.backoff(SystemClock.elapsedRealtime());
            endCue(true);
        }
    }

    void release() {
        gate.setAudible(false);
        endCue(true);
        samples = null;
    }

    private void endCue(boolean releaseTrack) {
        ui.removeCallbacks(finishCue);
        ++focusGeneration; // Ignore callbacks from abandoned requests.
        if (track != null) {
            try {
                if (startedPlaying) track.stop();
                track.flush();
                if (!releaseTrack && track.reloadStaticData() != AudioTrack.SUCCESS) {
                    releaseTrack = true;
                }
            } catch (RuntimeException ignored) {
                releaseTrack = true;
            }
            if (releaseTrack) {
                track.release();
                track = null;
            }
        }
        startedPlaying = false;
        if (focus != null) {
            manager.abandonAudioFocusRequest(focus);
            focus = null;
        }
    }
}
