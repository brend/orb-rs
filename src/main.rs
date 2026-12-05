use orb_rs::World;

#[derive(Debug)]
struct Health {
    hp: i32,
}

fn main() {
    let mut world = World::new();
    let e = world.create();
    world
        .add(e, Health { hp: 100 })
        .expect("this entity should have been alive");

    for (_, health) in world.query_mut::<(Health,)>() {
        health.hp /= 2;
    }

    for x in world.query1::<Health>() {
        println!("{:?}", x);
    }
}
