use demiurge_core::anthropos::{
    ANTHROPOS_OUTPUTS, AnthroposEngine, CognitiveInputs, CognitiveTier, MindAction, breed_traits,
};

#[test]
fn anthropos_learning_measurably_shifts_decisions_after_trauma() {
    let all_open = [true; ANTHROPOS_OUTPUTS];
    let probe = CognitiveInputs {
        hunger: 0.72,
        fatigue: 0.15,
        health: 0.85,
        nearby_threat: 0.45,
        resource_density: 0.60,
        ..CognitiveInputs::default()
    };

    let mut naive = AnthroposEngine::new(4507, 16).unwrap();
    let mut experienced = AnthroposEngine::new(4507, 16).unwrap();
    naive.ensure_agent(1, CognitiveTier::SapientCitizen, [500; 6], false).unwrap();
    experienced.ensure_agent(1, CognitiveTier::SapientCitizen, [500; 6], true).unwrap();

    let baseline_a = naive.decide(1, 1, probe, &all_open).unwrap();
    let baseline_b = experienced.decide(1, 1, probe, &all_open).unwrap();
    assert_eq!(baseline_a, baseline_b);

    // Expose experienced agent to repeated negative trauma after foraging near danger
    for t in 2..=14 {
        let _ = experienced.decide(1, t, probe, &all_open).unwrap();
        let _ = experienced
            .learn_from_experience(1, t, MindAction::Forage, -0.95, 10, 12, 14)
            .unwrap();
    }

    let after_naive = naive.inspect(1).unwrap();
    let after_exp = experienced.inspect(1).unwrap();
    assert_eq!(after_naive.learning_events, 0);
    assert!(after_exp.learning_events > 0);
    assert!(after_exp.weight_delta_l1 > 0.01);
    assert!(after_exp.memory_count >= 4);
    assert!(
        after_exp.output_scores != after_naive.output_scores,
        "experience must measurably alter computed neural output scores"
    );

    // Confirm BRN1 + MNM1 persistence restores learned neural state intact
    let blob = experienced.export_brains_and_memories();
    let mut reloaded = AnthroposEngine::new(4507, 16).unwrap();
    let count = reloaded.import_brains_and_memories(&blob).unwrap();
    assert_eq!(count, 1);
    let r_insp = reloaded.inspect(1).unwrap();
    assert_eq!(r_insp.learning_events, after_exp.learning_events);
    assert!((r_insp.weight_delta_l1 - after_exp.weight_delta_l1).abs() < 1e-4);
    assert!(r_insp.memory_count >= 4);
}

#[test]
fn hereditas_trait_breeding_is_deterministic_and_bounded() {
    let a = [600, 400, 700, 500, 450, 550];
    let b = [480, 620, 520, 640, 510, 490];
    let c1 = breed_traits(99, 1, a, b);
    let c2 = breed_traits(99, 1, a, b);
    assert_eq!(c1, c2);
    assert!(c1.iter().all(|&v| v <= 1000));
}
