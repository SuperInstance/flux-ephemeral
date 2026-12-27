use flux_ephemeral::{Manager, TaskState};
#[test]
fn terminal_states_are_final() {
    let mut m = Manager::new();
    let id = m.spawn_at("x", 1, 100, 10, 10, true, 0);
    m.cancel(id).unwrap();
    assert!(m.start(id).is_err() && m.cancel(id).is_err());
    assert_eq!(m.tick(1000), Vec::<u32>::new());
    assert_eq!(m.find(id).unwrap().state, TaskState::Cancelled);
}
#[test]
fn cpu_accumulates_mem_sets() {
    let mut m = Manager::new();
    let id = m.spawn_at("x", 1, 100, 100, 100, false, 0);
    m.start(id).unwrap();
    m.report_mem(id, 90).unwrap();
    m.report_mem(id, 90).unwrap(); // set, not accumulate: still alive
    assert_eq!(m.find(id).unwrap().state, TaskState::Running);
    m.report_cpu(id, 60).unwrap();
    assert!(m.report_cpu(id, 41).is_err()); // 101 > 100 accumulates
    assert_eq!(m.find(id).unwrap().state, TaskState::Failed);
}
#[test]
fn spawn_anchors_at_zero_and_deadline_saturates() {
    let mut m = Manager::new();
    let id = m.spawn("x", 1, 10, 10, 10, false);
    assert_eq!(m.find(id).unwrap().deadline, 10);
    let id2 = m.spawn_at("y", 1, u64::MAX, 10, 10, false, 5);
    assert_eq!(m.find(id2).unwrap().deadline, u64::MAX);
}
