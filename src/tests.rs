use super::{Entity, Pool, World};
use std::panic::{AssertUnwindSafe, catch_unwind};

#[test]
fn chained_exclusions_preserve_row_order_and_follow_membership_changes() {
    struct Sleeping;
    struct Frozen;
    let mut world = World::new();
    let entities = [
        world.create(),
        world.create(),
        world.create(),
        world.create(),
    ];
    let [first, asleep, frozen, last] = entities;
    for (i, entity) in entities.into_iter().enumerate() {
        world.add(entity, i).unwrap();
        world.add(entity, 'v').unwrap();
    }
    world.add(asleep, Sleeping).unwrap();
    world.add(frozen, Frozen).unwrap();
    let matches = |world: &World| {
        world
            .query::<(char, usize)>()
            .without::<Sleeping>()
            .without::<Frozen>()
            .map(|(e, c, i)| (e, *c, *i))
            .collect::<Vec<_>>()
    };
    assert_eq!(matches(&world), [(first, 'v', 0), (last, 'v', 3)]);
    world.remove::<Sleeping>(asleep).unwrap();
    world.add(first, Frozen).unwrap();
    assert_eq!(matches(&world), [(asleep, 'v', 1), (last, 'v', 3)]);
}

#[test]
fn excluding_an_absent_type_preserves_rows_and_a_required_type_excludes_all() {
    let mut world = World::new();
    let entity = world.create();
    world.add(entity, 5_u32).unwrap();
    assert_eq!(
        world.query::<(u32,)>().without::<char>().next(),
        Some((entity, &5))
    );
    assert_eq!(world.pools.len(), 1);
    assert_eq!(
        world.query::<(u32, u32, u32)>().without::<u32>().next(),
        None
    );
}

#[test]
fn tuple_queries_return_only_complete_rows_in_requested_order() {
    let mut world = World::new();
    let first = world.create();
    let second = world.create();
    let partial = world.create();
    for (entity, value) in [(first, 1_u32), (second, 2), (partial, 3)] {
        world.add(entity, value).unwrap();
    }
    for entity in [first, second, partial] {
        world.add(entity, 'v').unwrap();
    }
    assert_eq!(world.query::<(u32, bool, char)>().next(), None);
    for entity in [second, first] {
        world.add(entity, true).unwrap();
    }
    assert_eq!(
        world.query::<(u32, bool, char)>().collect::<Vec<_>>(),
        [(second, &2, &true, &'v'), (first, &1, &true, &'v')]
    );
    world.remove::<char>(second).unwrap();
    assert_eq!(
        world.query::<(char, u32, bool)>().collect::<Vec<_>>(),
        [(first, &'v', &1, &true)]
    );
    assert_eq!(world.query::<(bool,)>().count(), 2);
    assert_eq!(world.query::<(bool, bool)>().count(), 2);
    assert_eq!(world.query::<(bool, bool, bool)>().count(), 2);
}

#[test]
fn query1_yields_current_components_after_removal_and_replacement() {
    let mut world = World::new();
    assert_eq!(world.query1::<char>().next(), None);
    assert!(world.pools.is_empty());

    let removed = world.create();
    let kept = world.create();
    world.add(removed, 'a').unwrap();
    world.add(kept, 'b').unwrap();
    world.destroy(removed);
    world.add(kept, 'c').unwrap();
    assert_eq!(world.query1::<char>().collect::<Vec<_>>(), [(kept, &'c')]);
    world.remove::<char>(kept).unwrap();
    assert_eq!(world.query1::<char>().next(), None);
}

#[test]
fn query2_joins_by_entity_and_preserves_requested_type_order() {
    let mut world = World::new();
    let only_a = world.create();
    let both = world.create();
    let only_b = world.create();
    let extra_b = world.create();
    world.add(only_a, 1_u32).unwrap();
    world.add(both, 2_u32).unwrap();
    world.add(only_b, 'x').unwrap();
    world.add(extra_b, 'y').unwrap();
    world.add(both, 'z').unwrap();

    assert_eq!(
        world.query2::<u32, char>().collect::<Vec<_>>(),
        [(both, &2, &'z')]
    );
    assert_eq!(
        world.query2::<char, u32>().collect::<Vec<_>>(),
        [(both, &'z', &2)]
    );
}

#[test]
fn query2_supports_missing_empty_and_repeated_pools() {
    let mut world = World::new();
    let entity = world.create();
    world.add(entity, 5_u32).unwrap();
    assert_eq!(world.query2::<u32, char>().next(), None);
    assert_eq!(world.query2::<char, u32>().next(), None);
    assert_eq!(world.pools.len(), 1);
    assert_eq!(world.query2::<u32, u32>().next(), Some((entity, &5, &5)));

    world.add(entity, 'v').unwrap();
    world.remove::<char>(entity).unwrap();
    assert_eq!(world.query2::<u32, char>().next(), None);
}

#[test]
fn query2_visits_matches_in_the_smaller_pools_dense_order() {
    let mut world = World::new();
    let first = world.create();
    let second = world.create();
    let extra = world.create();
    for entity in [first, second, extra] {
        world.add(entity, 1_u32).unwrap();
    }
    for entity in [second, first] {
        world.add(entity, 'v').unwrap();
    }

    let mut rows = world.query2::<u32, char>();
    assert_eq!(rows.next().unwrap().0, second);
    assert_eq!(rows.next().unwrap().0, first);
    assert!(rows.next().is_none());
}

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

    assert_eq!(pool.entities(), &[high, low]);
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
        assert_eq!(pool.entities(), &[live]);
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
            assert_eq!(pool.entities().len(), handles.len() - step - 1);
            assert_eq!(pool.values.len(), pool.entities().len());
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
    assert_eq!(pool.entities(), &[fresh]);
}

#[test]
fn destroying_twice_recycles_a_slot_only_once() {
    let mut world = World::new();
    let old = world.create();
    assert!(world.is_alive(old));
    world.destroy(old);
    assert!(!world.is_alive(old));
    world.destroy(old);

    let fresh = world.create();
    assert_eq!(fresh.slot, old.slot);
    assert_eq!(fresh.generation, old.generation + 1);
    world.destroy(old);
    let other = world.create();
    assert_ne!(other.slot, fresh.slot);
    assert!(world.is_alive(fresh));
    assert!(world.is_alive(other));
    assert!(!world.is_alive(old));
}

#[test]
fn foreign_and_out_of_range_handles_leave_the_world_intact() {
    let mut first = World::new();
    let mut second = World::new();
    let own = first.create();
    let foreign = second.create();
    assert_eq!(own.slot, foreign.slot);
    assert_eq!(own.generation, foreign.generation);
    for invalid in [
        foreign,
        Entity {
            slot: usize::MAX,
            ..own
        },
    ] {
        assert!(!first.is_alive(invalid));
        first.destroy(invalid);
    }
    assert_ne!(first.create().slot, own.slot);
    assert!(first.is_alive(own));
    assert!(second.is_alive(foreign));
}

#[test]
fn a_slot_at_its_final_generation_is_retired() {
    let mut world = World::new();
    let initial = world.create();
    // Reach the rollover boundary without cycling the slot u64::MAX times.
    world.entities.entities[initial.slot].generation = u64::MAX - 1;
    world.destroy(Entity {
        generation: u64::MAX - 1,
        ..initial
    });
    let last = world.create();
    assert_eq!(last.slot, initial.slot);
    assert_eq!(last.generation, u64::MAX);
    world.destroy(last);
    assert!(!world.is_alive(last));
    assert_ne!(world.create().slot, last.slot);
    assert!(!world.is_alive(initial));
}

#[test]
fn destroying_an_entity_clears_all_its_components_before_slot_reuse() {
    #[derive(Debug, PartialEq)]
    struct Position(i32);
    #[derive(Debug, PartialEq)]
    struct Health(u32);

    let mut world = World::new();
    let old = world.create();
    world.add(old, Position(3)).unwrap();
    world.add(old, Health(10)).unwrap();
    assert_eq!(world.get::<Position>(old), Some(&Position(3)));
    assert_eq!(world.get::<Health>(old), Some(&Health(10)));

    world.destroy(old);
    let fresh = world.create();
    assert_eq!(fresh.slot, old.slot);
    assert_ne!(fresh.generation, old.generation);
    assert_eq!(world.get::<Position>(fresh), None);
    assert_eq!(world.get::<Health>(fresh), None);

    world.add(fresh, Position(7)).unwrap();
    world.add(fresh, Health(20)).unwrap();
    assert_eq!(world.get::<Position>(fresh), Some(&Position(7)));
    assert_eq!(world.get::<Health>(fresh), Some(&Health(20)));
    assert_eq!(world.get::<Position>(old), None);
    assert_eq!(world.get::<Health>(old), None);
}

#[test]
fn mutating_and_removing_a_component_preserves_other_components() {
    let mut world = World::new();
    let first = world.create();
    let second = world.create();
    world.add(first, String::from("red")).unwrap();
    world.add(first, 42_u32).unwrap();
    world.add(second, String::from("blue")).unwrap();

    assert!(world.has::<String>(first));
    world.get_mut::<String>(first).unwrap().push('!');
    assert_eq!(world.get::<String>(first).unwrap(), "red!");
    assert_eq!(
        world.remove::<String>(first).unwrap().as_deref(),
        Some("red!")
    );

    assert!(!world.has::<String>(first));
    assert!(world.get_mut::<String>(first).is_none());
    assert_eq!(world.remove::<String>(first).unwrap(), None);
    assert_eq!(world.get::<u32>(first), Some(&42));
    assert_eq!(world.get::<String>(second).unwrap(), "blue");
}

#[test]
fn looking_up_or_removing_an_unregistered_type_leaves_the_registry_empty() {
    let mut world = World::new();
    let live = world.create();

    assert_eq!(world.get::<u32>(live), None);
    assert!(world.get_mut::<u32>(live).is_none());
    assert!(!world.has::<u32>(live));
    assert_eq!(world.remove::<u32>(live).unwrap(), None);
    assert!(world.pools.is_empty());
}

#[test]
fn world_component_operations_reject_dead_stale_and_foreign_handles() {
    let mut world = World::new();
    let stale = world.create();
    world.destroy(stale);
    assert!(world.add(stale, 1_u32).is_err());
    assert!(world.remove::<u32>(stale).is_err());
    assert!(world.pools.is_empty());

    let live = world.create();
    world.add(live, 7_u32).unwrap();
    let mut other_world = World::new();
    let other = other_world.create();
    other_world.destroy(other);
    let foreign = other_world.create();
    assert_eq!(foreign.slot, live.slot);
    assert_eq!(foreign.generation, live.generation);

    for invalid in [stale, foreign] {
        assert!(world.add(invalid, 99_u32).is_err());
        assert!(world.remove::<u32>(invalid).is_err());
        assert_eq!(world.get::<u32>(invalid), None);
        assert!(world.get_mut::<u32>(invalid).is_none());
        assert!(!world.has::<u32>(invalid));
        assert_eq!(world.get::<u32>(live), Some(&7));
    }
}
