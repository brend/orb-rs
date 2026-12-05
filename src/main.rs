fn main() {
    println!("Hello, world!");
}

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Entity {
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

    fn entites(&self) -> &[Entity] {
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
