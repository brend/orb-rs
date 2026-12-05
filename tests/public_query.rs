use orb_rs::World;

#[test]
fn tuple_query_excludes_entities_with_the_specified_component() {
    struct Hidden;

    let mut world = World::new();
    let visible = world.create();
    let hidden = world.create();
    world.add(visible, 10_u32).unwrap();
    world.add(hidden, 20_u32).unwrap();
    world.add(hidden, Hidden).unwrap();

    let rows: Vec<_> = world.query::<(u32,)>().without::<Hidden>().collect();
    assert_eq!(rows, vec![(visible, &10)]);
}

#[test]
fn mutable_queries_join_in_dense_order_and_update_retained_rows() {
    let mut world = World::new();
    let first = world.create();
    let second = world.create();
    let partial = world.create();
    for entity in [first, second, partial] {
        world.add(entity, 1_u32).unwrap();
    }
    for entity in [second, first] {
        world.add(entity, true).unwrap();
        world.add(entity, String::new()).unwrap();
    }

    assert_eq!(world.query_mut::<(u32, char)>().count(), 0);
    for (_, n) in world.query_mut::<(u32,)>() {
        *n += 1;
    }
    for (_, flag, n) in world.query_mut::<(bool, u32)>() {
        *flag = false;
        *n += 2;
    }
    let rows: Vec<_> = world.query_mut::<(String, u32, bool)>().collect();
    assert_eq!(
        rows.iter().map(|row| row.0).collect::<Vec<_>>(),
        [second, first]
    );
    for (_, label, n, flag) in rows {
        label.push('x');
        *n *= 2;
        *flag = !*flag;
    }
    for entity in [first, second] {
        assert_eq!(world.get::<u32>(entity), Some(&8));
        assert_eq!(world.get::<bool>(entity), Some(&true));
        assert_eq!(world.get::<String>(entity).unwrap(), "x");
    }
    assert_eq!(world.get::<u32>(partial), Some(&2));
}

#[test]
#[should_panic(expected = "mutable queries require distinct component types")]
fn mutable_query_rejects_repeated_types_even_in_an_empty_world() {
    World::new().query_mut::<(u32, char, u32)>().count();
}
