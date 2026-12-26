use demiurge_core::neural_fixture::{Controller,Intent,SNAPSHOT_BYTES};
fn main() {
    let input = [92,68,33,12];
    let all = [true;3];
    let forage_only = [true,false,false];
    for (id,reward,learning) in [(1,27,true),(2,-27,true),(3,27,false),(4,-27,false)] {
        let mut agent=Controller::new(id,learning).unwrap();
        let initial=agent.select(input,all).unwrap();
        agent.discard().unwrap();
        for _ in 0..4 {
            let selected=agent.select(input,forage_only).unwrap();
            assert_eq!(selected.intent,Intent::Forage);
            agent.settle(selected.intent,reward).unwrap();
        }
        let saved=agent.snapshot();
        let mut clone=Controller::from_snapshot(&saved).unwrap();
        let probe=agent.select(input,all).unwrap();
        assert_eq!(clone.select(input,all).unwrap(),probe);
        assert_eq!(agent.snapshot(),clone.snapshot());
        println!("id={id} learning={learning} reward={reward:+} trials=4 before={:?}/{:?} after={:?}/{:?} hidden={:?} checkpoint={SNAPSHOT_BYTES}B",
            initial.intent,initial.scores,probe.intent,probe.scores,agent.hidden());
    }
}
