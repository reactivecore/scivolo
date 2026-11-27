//! The arena of hash-consed types, shared with forks (ADR 0147).

use super::{Type, TypeId, Types};
use crate::shared::Layer;
use rustc_hash::FxHashMap;

/// The types by their index, and the ids of the hash-consed ones.
#[derive(Clone, Default)]
pub struct TypeLayer {
    all: Vec<Type>,
    ids: FxHashMap<Type, TypeId>,
}

impl Layer for TypeLayer {
    fn count(&self) -> u32 {
        self.all.count()
    }

    #[inline]
    fn holds(&self, index: u32) -> bool {
        self.all.holds(index)
    }

    fn absorb(&mut self, above: Self) {
        self.all.extend(above.all);
        self.ids.extend(above.ids);
    }
}

impl Types {
    /// Returns the id of type `t`, adding it when it is new: equal types share one id.
    pub fn intern(&mut self, t: Type) -> TypeId {
        if let Some(id) = self.arena.find(|layer, _| layer.ids.get(&t).copied()) {
            return id;
        }
        let id = self.push_unshared(t);
        self.arena.top().ids.insert(t, id);
        id
    }

    /// Adds type `t` with a new id that interning does not give it.
    pub fn push_unshared(&mut self, t: Type) -> TypeId {
        let id = TypeId(self.arena.next_id());
        self.arena.top().all.push(t);
        id
    }

    /// The type with id `id`.
    #[inline]
    pub fn get(&self, id: TypeId) -> &Type {
        self.arena.get(id.0, |layer, index| &layer.all[index as usize])
    }

    /// Returns a fork that sees the types, names and lists so far: what the fork interns gets ids
    /// above them and stays its own (ADR 0147).
    pub fn fork(&self) -> Types {
        Types {
            arena: self.arena.fork(),
            names: self.names.fork(),
            lists: self.lists.fork(),
            params: self.params.fork(),
            annotation_trees: self.annotation_trees.fork(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Type, Types};

    #[test]
    fn a_fork_sees_the_base_and_keeps_its_types() {
        let mut base = Types::default();
        let a = base.intern(Type::Error);
        let name = base.intern_name("x");
        let args = [a, a];
        let applied = base.intern_applied(a, &args);
        let mut fork = base.fork();
        assert_eq!(
            (fork.intern(Type::Error), fork.intern_applied(a, &args), fork.intern_name("x")),
            (a, applied, name)
        );

        let wildcard = fork.intern(Type::Wildcard(Some(a)));
        let three = fork.intern_applied(a, &[a, a, a]);
        assert_eq!(*fork.get(wildcard), Type::Wildcard(Some(a)));
        assert!(matches!(fork.get(three), Type::Applied(..)));
        let y = fork.intern_name("y");

        let mut other = base.fork();
        assert_eq!(other.intern(Type::NoPrefix), wildcard, "forks number from the base on");
        drop(fork);
        assert_eq!(*base.get(applied), *other.get(applied));
        assert_eq!((base.intern(Type::Wildcard(Some(a))), base.intern_name("z")), (wildcard, y));
        assert_eq!(base.name(name), "x");
    }

    #[test]
    fn entries_added_beside_a_fork_keep_their_ids_and_interning_after_it() {
        let mut base = Types::default();
        let a = base.intern(Type::Error);
        let x = base.intern_name("x");
        let applied = base.intern_applied(a, &[a, a]);
        let fork = base.fork();
        let wildcard = base.intern(Type::Wildcard(Some(a)));
        let y = base.intern_name("y");
        let three = base.intern_applied(a, &[a, a, a]);
        assert_eq!(base.intern(Type::Wildcard(Some(a))), wildcard);
        drop(fork);

        assert_eq!((base.intern(Type::Error), base.intern(Type::Wildcard(Some(a)))), (a, wildcard));
        assert_eq!((base.intern_name("x"), base.intern_name("y"), base.name(y)), (x, y, "y"));
        assert_eq!(base.intern_joined_name("y", ""), y);
        assert_eq!((base.intern_applied(a, &[a, a]), base.intern_applied(a, &[a, a, a])), (applied, three));
        assert_eq!(*base.get(wildcard), Type::Wildcard(Some(a)));
        assert!(base.arena.unique_base().is_some());
    }
}
