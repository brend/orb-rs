use std::{
    any::{Any, TypeId},
    collections::HashMap,
    sync::atomic::{AtomicU64, Ordering},
};

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entity {
    world: u64,
    slot: usize,
    generation: u64,
}

struct Pool<T> {
    entities: Vec<Entity>,
    values: Vec<T>,
    // sparse maps entity slot to dense index
    sparse: Vec<Option<usize>>,
}

impl<T> Pool<T> {
    fn new() -> Self {
        Self {
            entities: Vec::new(),
            values: Vec::new(),
            sparse: Vec::new(),
        }
    }

    fn index(&self, entity: Entity) -> Option<usize> {
        let i = self.sparse.get(entity.slot).copied().flatten()?;
        (self.entities[i] == entity).then_some(i)
    }

    fn get(&self, entity: Entity) -> Option<&T> {
        self.index(entity).map(|i| &self.values[i])
    }

    fn get_mut(&mut self, entity: Entity) -> Option<&mut T> {
        let i = self.index(entity)?;
        Some(&mut self.values[i])
    }

    fn entities(&self) -> &[Entity] {
        &self.entities
    }

    fn has(&self, entity: Entity) -> bool {
        self.index(entity).is_some()
    }

    fn add(&mut self, entity: Entity, value: T) {
        if let Some(i) = self.sparse.get(entity.slot).copied().flatten() {
            assert_eq!(
                self.entities[i], entity,
                "slot belongs to a different entity"
            );
            self.values[i] = value;
            return;
        }

        if entity.slot >= self.sparse.len() {
            self.sparse.resize(entity.slot + 1, None);
        }

        let i = self.entities.len();
        self.entities.push(entity);
        self.values.push(value);
        self.sparse[entity.slot] = Some(i);
    }

    fn remove(&mut self, entity: Entity) -> Option<T> {
        let i = self.index(entity)?;
        self.entities.swap_remove(i);
        let removed = self.values.swap_remove(i);
        self.sparse[entity.slot] = None;

        // The former last entity may now occupy i
        if let Some(moved) = self.entities.get(i) {
            self.sparse[moved.slot] = Some(i);
        }

        if self.entities.is_empty() {
            self.sparse.clear();
        }

        Some(removed)
    }
}

struct Slot {
    generation: u64,
    is_alive: bool,
}

struct EntityManager {
    world: u64,
    entities: Vec<Slot>,
    free_slots: Vec<usize>,
}

impl EntityManager {
    fn new() -> Self {
        static NEXT_WORLD: AtomicU64 = AtomicU64::new(0);
        let world = NEXT_WORLD
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
            .expect("world IDs exhausted");
        Self {
            world,
            entities: Vec::new(),
            free_slots: Vec::new(),
        }
    }

    fn create(&mut self) -> Entity {
        let slot = if let Some(slot) = self.free_slots.pop() {
            self.entities[slot].is_alive = true;
            slot
        } else {
            let slot = self.entities.len();
            self.entities.push(Slot {
                generation: 0,
                is_alive: true,
            });
            slot
        };
        Entity {
            world: self.world,
            slot,
            generation: self.entities[slot].generation,
        }
    }

    fn is_alive(&self, entity: Entity) -> bool {
        entity.world == self.world
            && self
                .entities
                .get(entity.slot)
                .is_some_and(|slot| slot.is_alive && slot.generation == entity.generation)
    }

    fn destroy(&mut self, entity: Entity) {
        if !self.is_alive(entity) {
            return;
        }
        let slot = &mut self.entities[entity.slot];
        slot.is_alive = false;
        if let Some(next) = slot.generation.checked_add(1) {
            slot.generation = next;
            self.free_slots.push(entity.slot);
        }
    }
}

trait ErasedPool: Any {
    fn remove_entity(&mut self, entity: Entity);
}

impl<T: 'static> ErasedPool for Pool<T> {
    fn remove_entity(&mut self, entity: Entity) {
        self.remove(entity);
    }
}

#[derive(Debug)]
pub struct DeadEntity;

pub struct World {
    entities: EntityManager,
    pools: HashMap<TypeId, Box<dyn ErasedPool>>,
}

pub trait QueryRow {
    fn entity(&self) -> Entity;
}

impl<A> QueryRow for (Entity, &A) {
    fn entity(&self) -> Entity {
        self.0
    }
}

impl<A, B> QueryRow for (Entity, &A, &B) {
    fn entity(&self) -> Entity {
        self.0
    }
}

impl<A, B, C> QueryRow for (Entity, &A, &B, &C) {
    fn entity(&self) -> Entity {
        self.0
    }
}

pub struct QueryIter<'w, I> {
    world: &'w World,
    rows: I,
}

impl<I: Iterator> Iterator for QueryIter<'_, I> {
    type Item = I::Item;

    fn next(&mut self) -> Option<Self::Item> {
        self.rows.next()
    }
}

impl<'w, I: Iterator> QueryIter<'w, I>
where
    I::Item: QueryRow,
{
    pub fn without<T: 'static>(self) -> QueryIter<'w, impl Iterator<Item = I::Item>> {
        let excluded = self.world.pool::<T>();
        QueryIter {
            world: self.world,
            rows: self
                .rows
                .filter(move |row| !excluded.is_some_and(|pool| pool.has(row.entity()))),
        }
    }
}

pub trait ReadQuery<'w> {
    type Row: QueryRow;
    fn iter(world: &'w World) -> impl Iterator<Item = Self::Row>;
}

impl<'w, A: 'static> ReadQuery<'w> for (A,) {
    type Row = (Entity, &'w A);

    fn iter(world: &'w World) -> impl Iterator<Item = Self::Row> {
        world.query1::<A>()
    }
}

impl<'w, A: 'static, B: 'static> ReadQuery<'w> for (A, B) {
    type Row = (Entity, &'w A, &'w B);

    fn iter(world: &'w World) -> impl Iterator<Item = Self::Row> {
        world.query2::<A, B>()
    }
}

impl<'w, A: 'static, B: 'static, C: 'static> ReadQuery<'w> for (A, B, C) {
    type Row = (Entity, &'w A, &'w B, &'w C);

    fn iter(world: &'w World) -> impl Iterator<Item = Self::Row> {
        let pools = world
            .pool::<A>()
            .zip(world.pool::<B>())
            .zip(world.pool::<C>());
        pools.into_iter().flat_map(|((a, b), c)| {
            // As in query2, the last requested pool wins ties.
            let candidates = [c.entities(), b.entities(), a.entities()]
                .into_iter()
                .min_by_key(|entities| entities.len())
                .unwrap();
            candidates.iter().filter_map(move |&entity| {
                Some((entity, a.get(entity)?, b.get(entity)?, c.get(entity)?))
            })
        })
    }
}

/// A tuple of component types that can be borrowed together for mutation.
pub trait WriteQuery<'w> {
    type Row;
    fn iter_mut(world: &'w mut World) -> impl Iterator<Item = Self::Row>;
}

impl<'w, A: 'static> WriteQuery<'w> for (A,) {
    type Row = (Entity, &'w mut A);

    fn iter_mut(world: &'w mut World) -> impl Iterator<Item = Self::Row> {
        world
            .pools
            .get_mut(&TypeId::of::<A>())
            .into_iter()
            .flat_map(|entry| {
                let pool = typed_pool_mut::<A>(entry);
                pool.entities.iter().copied().zip(&mut pool.values)
            })
    }
}

fn typed_pool_mut<T: 'static>(entry: &mut Box<dyn ErasedPool>) -> &mut Pool<T> {
    let pool: &mut dyn Any = entry.as_mut();
    pool.downcast_mut()
        .expect("component type must match its pool")
}

// Taking each dense entry once lets callers retain multiple rows simultaneously.
fn indexed_values_mut<'w, T>(
    pool: &'w mut Pool<T>,
) -> (&'w [Entity], impl FnMut(Entity) -> Option<&'w mut T>) {
    let sparse = &pool.sparse;
    let entities = pool.entities.as_slice();
    let mut values: Vec<_> = pool.values.iter_mut().map(Some).collect();
    (entities, move |entity| {
        let i = sparse.get(entity.slot).copied().flatten()?;
        if entities[i] != entity {
            return None;
        }
        values[i].take()
    })
}

macro_rules! impl_write_join {
    ($(($ty:ident, $pool:ident, $take:ident)),+) => {
        impl<'w, $($ty: 'static),+> WriteQuery<'w> for ($($ty,)+) {
            type Row = (Entity, $(&'w mut $ty),+);

            fn iter_mut(world: &'w mut World) -> impl Iterator<Item = Self::Row> {
                let keys = [$(TypeId::of::<$ty>()),+];
                for (i, key) in keys.iter().enumerate() {
                    assert!(!keys[..i].contains(key), "mutable queries require distinct component types");
                }
                let pools = world.pools.get_disjoint_mut(keys.each_ref());
                let joined = match pools {
                    [$(Some($pool)),+] => Some(($(indexed_values_mut(typed_pool_mut::<$ty>($pool)),)+)),
                    _ => None,
                };
                joined.into_iter().flat_map(|($(($pool, mut $take),)+)| {
                    // Match read-query order, including the last pool winning ties.
                    let candidates = [$($pool),+].into_iter().rev()
                        .min_by_key(|entities| entities.len()).unwrap();
                    candidates.iter().filter_map(move |&entity| {
                        Some((entity, $($take(entity)?),+))
                    })
                })
            }
        }
    };
}

impl_write_join!((A, a, take_a), (B, b, take_b));
impl_write_join!((A, a, take_a), (B, b, take_b), (C, c, take_c));

impl World {
    pub fn new() -> Self {
        Self {
            entities: EntityManager::new(),
            pools: HashMap::new(),
        }
    }

    pub fn create(&mut self) -> Entity {
        self.entities.create()
    }

    pub fn is_alive(&self, entity: Entity) -> bool {
        self.entities.is_alive(entity)
    }

    pub fn destroy(&mut self, entity: Entity) {
        if !self.is_alive(entity) {
            return;
        }

        for pool in self.pools.values_mut() {
            pool.remove_entity(entity);
        }

        self.entities.destroy(entity);
    }

    pub fn add<T: 'static>(&mut self, entity: Entity, value: T) -> Result<(), DeadEntity> {
        if !self.is_alive(entity) {
            return Err(DeadEntity);
        }

        let entry = self
            .pools
            .entry(TypeId::of::<T>())
            .or_insert_with(|| Box::new(Pool::<T>::new()));
        typed_pool_mut::<T>(entry).add(entity, value);
        Ok(())
    }

    pub fn get<T: 'static>(&self, entity: Entity) -> Option<&T> {
        if !self.is_alive(entity) {
            return None;
        }

        self.pool::<T>()?.get(entity)
    }

    fn pool<T: 'static>(&self) -> Option<&Pool<T>> {
        let entry = self.pools.get(&TypeId::of::<T>())?;
        let pool: &dyn Any = entry.as_ref();
        Some(
            pool.downcast_ref::<Pool<T>>()
                .expect("component type must match its pool"),
        )
    }

    /// Read one, two, or three component types in tuple order.
    pub fn query<'w, Q: ReadQuery<'w>>(&'w self) -> QueryIter<'w, impl Iterator<Item = Q::Row>> {
        QueryIter {
            world: self,
            rows: Q::iter(self),
        }
    }

    /// Mutably borrow one, two, or three distinct components per matching entity.
    ///
    /// ```
    /// use orb_rs::World;
    /// let mut world = World::new();
    /// let entity = world.create();
    /// world.add(entity, 5_i32).unwrap();
    /// world.add(entity, 2_u8).unwrap();
    /// for (_, position, velocity) in world.query_mut::<(i32, u8)>() {
    ///     *position += i32::from(*velocity);
    /// }
    /// assert_eq!(world.get::<i32>(entity), Some(&7));
    /// ```
    ///
    /// # Panics
    /// Panics if the tuple repeats a component type.
    pub fn query_mut<'w, Q: WriteQuery<'w>>(&'w mut self) -> impl Iterator<Item = Q::Row> {
        Q::iter_mut(self)
    }

    pub fn query1<T: 'static>(&self) -> impl Iterator<Item = (Entity, &T)> {
        self.pool::<T>()
            .into_iter()
            .flat_map(|pool| pool.entities().iter().copied().zip(&pool.values))
    }

    pub fn query2<A: 'static, B: 'static>(&self) -> impl Iterator<Item = (Entity, &A, &B)> {
        let pools = self.pool::<A>().zip(self.pool::<B>());
        pools.into_iter().flat_map(|(a, b)| {
            let candidates = if a.entities().len() < b.entities().len() {
                a.entities()
            } else {
                b.entities()
            };
            candidates
                .iter()
                .filter_map(move |&entity| Some((entity, a.get(entity)?, b.get(entity)?)))
        })
    }

    pub fn get_mut<T: 'static>(&mut self, entity: Entity) -> Option<&mut T> {
        if !self.is_alive(entity) {
            return None;
        }

        let entry = self.pools.get_mut(&TypeId::of::<T>())?;
        typed_pool_mut::<T>(entry).get_mut(entity)
    }

    pub fn has<T: 'static>(&self, entity: Entity) -> bool {
        self.get::<T>(entity).is_some()
    }

    pub fn remove<T: 'static>(&mut self, entity: Entity) -> Result<Option<T>, DeadEntity> {
        if !self.is_alive(entity) {
            return Err(DeadEntity);
        }

        let entry = self.pools.get_mut(&TypeId::of::<T>());

        Ok(entry.and_then(|entry| typed_pool_mut::<T>(entry).remove(entity)))
    }
}

pub mod game;

#[cfg(target_arch = "wasm32")]
pub mod browser;
