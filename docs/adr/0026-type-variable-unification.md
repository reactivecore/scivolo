# ADR 0026 — Type variables that bound each other are unified, in the outermost implicit search only across it

Status: accepted · Date: 2026-10-15

## Context
dotty unifies two type variables once each bounds the other (`ConstraintHandling.addLess`,
`unify`): one is replaced by the other, which keeps the variable of the lower nesting level, and
every bound added to a variable is first cleared of symbols nested deeper than it
(`legalBound`, `LevelAvoidMap`). Our constraint records `?a <: ?b` as `?b` in `?a`'s upper bound
and has no nesting levels. Without unification, singleton lower bounds stay below another
variable and are refused, and large literals compare unions of growing bounds again and again
(tests/pos/i20521).

## Decision
- **Unification:** `?v <: ?w` where `?w`'s upper bound already holds `?v` instantiates one to the
  other, which takes the bounds of both. As in dotty, the one of the lower level is kept, `?w`
  at equal levels.
- **Levels:** a variable's level is the number of symbols defined when it was made; a symbol
  owned by a method or value, or nested in one, defined after the variable counts as deeper.
- **Avoidance:** a lower bound added to a variable, and the bounds a unification moves to the
  kept variable, are cleared of deeper symbols only where that is exact. At covariant positions
  a local class without members of its own becomes its parents, a local value its dealiased
  type, a class member of a local value is selected on the value's type, and a younger variable
  becomes a new variable above it at the older level (dotty's `legalVar`); a type member of a
  local value becomes its alias, or its bound where not invariant. Any other deeper symbol,
  class, type or value, prevents the unification, and in a lower bound refuses the unit.
- **Checks:** a block whose result type has a variable whose bounds refer to the block's
  definitions, also through other variables, is refused. This also refuses tests/pos/i8900a3,
  whose tree from dotty leaves the block's class in the type of a definition outside it. A
  check of all trees after zonking is not made for the same reason.
- **Implicit searches:** while an implicit argument is searched, a variable made before the
  outermost search is unified with another made before it or with a variable of a candidate of
  that search (`f[B >: C](using Ordering[B])` with `ordered[A]: Ordering[A]`; without it the two
  bound each other in a cycle the satisfiability checks cannot close), as `result[T]` against
  the context parameter `WR[U]` makes `T` and `U` one. Two variables of candidates of the
  outermost search are not unified. In nested searches all variables are unified, as in dotty:
  `id[F2]: WrapperConvert[F2, F2]` for `WrapperConvert[F1, CB]` makes `F2` and `F1` one, where
  `F2 <: F1 & CB` would instantiate `F2` to an intersection of type constructors (i18062).
- **Upper bounds through variables:** a variable instantiated from an upper bound that holds
  another variable takes the intersection of its parts without those above another part, an open
  variable compared by its upper bound (dotty's `fullUpperBound`, joined by `&`): `ShapeLevel &
  ?L` with `?L <: Flat` gives `?L` (tests/pos/t7983).
- **Candidates:** as in dotty's `typedImplicit`, a candidate is interpolated against the expected
  type once its implicit arguments are applied; one without implicit parameters is not, and its
  open variables, constructor variables included, stay for the enclosing typing
  (`util.Random.shuffle(xs)`). A candidate's definition is completed before its attempt starts
  (`completeInCreationContext`). Not taken: refusing a candidate whose value type applies an open
  constructor variable (#123), and completing inside the attempt (#103).

## Consequences
- The symbol count is a coarse level in both directions: a variable made after a block's
  definitions, as an overloaded method's after its arguments are typed, does not see them as
  deeper, and a symbol defined after a variable but outside its scope counts as deeper. The
  first case is left to the checks, the second only refuses or widens a lower bound.
- Where dotty approximates further (refinements, local aliases, invariant or contravariant
  positions, a block's open variables), we refuse; so a lambda returning a fresh local class
  inside an invariant type (`xs.map { x => class C; Ref(new C) }`) is refused.
