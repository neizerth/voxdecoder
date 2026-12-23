use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

#[test]
fn accelerator_capacity_defaults_to_one() {
    let pool = ResourcePool::new(BTreeMap::new());
    let need = BTreeMap::from([("metal_gpu".into(), 1u32)]);
    let _a = pool.acquire(&need);
    assert!(!can_lease(
        &pool.capacity,
        &pool.state.lock().unwrap(),
        &need
    ));
}

#[test]
fn serializes_contended_class() {
    let pool = Arc::new(ResourcePool::new(BTreeMap::from([(
        "metal_gpu".into(),
        1u32,
    )])));
    let concurrent = Arc::new(AtomicUsize::new(0));
    let peak = Arc::new(AtomicUsize::new(0));
    let need = BTreeMap::from([("metal_gpu".into(), 1u32)]);

    thread::scope(|scope| {
        for _ in 0..3 {
            let pool = Arc::clone(&pool);
            let concurrent = Arc::clone(&concurrent);
            let peak = Arc::clone(&peak);
            let need = need.clone();
            scope.spawn(move || {
                let _lease = pool.acquire(&need);
                let now = concurrent.fetch_add(1, Ordering::SeqCst) + 1;
                peak.fetch_max(now, Ordering::SeqCst);
                thread::sleep(Duration::from_millis(30));
                concurrent.fetch_sub(1, Ordering::SeqCst);
            });
        }
    });
    assert_eq!(peak.load(Ordering::SeqCst), 1);
}
