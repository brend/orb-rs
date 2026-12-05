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
