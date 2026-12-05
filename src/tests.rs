use super::{Entity, Pool};
use std::panic::{AssertUnwindSafe, catch_unwind};

fn entity(slot: usize) -> Entity {
    Entity {
        world: 1,
        slot,
        generation: 0,
    }
}

#[test]
fn inserting_into_a_gap_and_replacing_preserve_dense_order() {
    let high = entity(100);
    let low = entity(2);
    let mut pool = Pool::new();
    pool.add(high, String::from("first"));
    pool.add(low, String::from("second"));
    pool.add(high, String::from("replacement"));
    pool.get_mut(low).unwrap().push('!');

    assert_eq!(pool.entites(), &[high, low]);
    assert_eq!(pool.values.len(), 2);
    assert_eq!(pool.get(high).map(String::as_str), Some("replacement"));
    assert_eq!(pool.get(low).map(String::as_str), Some("second!"));
}

#[test]
fn vacant_slots_inside_and_outside_the_sparse_vector_are_absent() {
    let mut pool = Pool::new();
    let present = entity(7);
    pool.add(present, 42);
    for absent in [entity(2), entity(8)] {
        assert!(!pool.has(absent));
        assert_eq!(pool.get(absent), None);
        assert_eq!(pool.get_mut(absent), None);
        assert_eq!(pool.remove(absent), None);
    }
    assert_eq!(pool.get(present), Some(&42));
}

#[test]
fn occupied_slots_reject_stale_and_foreign_handles_before_mutation() {
    let live = Entity {
        generation: 1,
        ..entity(4)
    };
    let mut pool = Pool::new();
    pool.add(live, 42);

    for other in [entity(4), Entity { world: 2, ..live }] {
        assert!(!pool.has(other));
        assert_eq!(pool.get(other), None);
        assert_eq!(pool.get_mut(other), None);
        assert_eq!(pool.remove(other), None);
        assert!(catch_unwind(AssertUnwindSafe(|| pool.add(other, 99))).is_err());
        assert_eq!(pool.entites(), &[live]);
        assert_eq!(pool.values, [42]);
        assert_eq!(pool.get(live), Some(&42));
    }
}

#[test]
fn every_removal_order_preserves_survivors_and_clears_the_empty_pool() {
    let handles = [entity(9), entity(3), entity(20)];
    for order in [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ] {
        let mut pool = Pool::new();
        for handle in handles {
            pool.add(handle, handle.slot);
        }
        for (step, &index) in order.iter().enumerate() {
            let removed = handles[index];
            assert_eq!(pool.remove(removed), Some(removed.slot));
            assert_eq!(pool.remove(removed), None);
            assert_eq!(pool.entites().len(), handles.len() - step - 1);
            assert_eq!(pool.values.len(), pool.entites().len());
            for &pending in &order[step + 1..] {
                let survivor = handles[pending];
                assert!(pool.has(survivor));
                assert_eq!(pool.get(survivor), Some(&survivor.slot));
            }
        }
        assert!(pool.sparse.is_empty());
    }
}

#[test]
fn a_recycled_slot_can_be_reused_after_removal() {
    let old = entity(12);
    let fresh = Entity {
        generation: 1,
        ..old
    };
    let mut pool = Pool::new();
    pool.add(old, 1);
    assert_eq!(pool.remove(old), Some(1));
    pool.add(fresh, 2);
    assert_eq!(pool.remove(old), None);
    assert_eq!(pool.get(fresh), Some(&2));
    assert_eq!(pool.entites(), &[fresh]);
}
