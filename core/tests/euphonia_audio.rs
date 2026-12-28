use demiurge_core::cosmogenesis::BiomeKind;
use demiurge_core::divinity::PowerCategory;
use demiurge_core::euphonia::{EuphoniaEngine, SoundEvent};

#[test]
fn euphonia_renders_bounded_deterministic_stereo_pcm_and_respects_mute() {
    let mut a = EuphoniaEngine::new();
    let mut b = EuphoniaEngine::new();
    a.set_environment(BiomeKind::DeepOcean, 0.8, 0.4, 0.7, 0.6);
    b.set_environment(BiomeKind::DeepOcean, 0.8, 0.4, 0.7, 0.6);
    a.trigger(SoundEvent::PowerCast(PowerCategory::Mythology), -0.4);
    b.trigger(SoundEvent::PowerCast(PowerCategory::Mythology), -0.4);

    let mut pcm_a = vec![0i16; 4096];
    let mut pcm_b = vec![0i16; 4096];
    let frames_a = a.render_stereo_i16(&mut pcm_a);
    let frames_b = b.render_stereo_i16(&mut pcm_b);
    assert_eq!(frames_a, 2048);
    assert_eq!(frames_a, frames_b);
    assert_eq!(pcm_a, pcm_b);
    assert!(pcm_a.iter().any(|&s| s.abs() > 100), "audio must not be silent");

    a.settings.muted = true;
    a.render_stereo_i16(&mut pcm_a);
    assert!(pcm_a.iter().all(|&s| s == 0), "muted audio must be zero");
}
