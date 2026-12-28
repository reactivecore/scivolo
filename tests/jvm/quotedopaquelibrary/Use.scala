object Same:
  opaque type Id = Int
  val id: Id = 1
  class Holder(val id: Id)
  class Boxed[X](val id: Id, val x: X)
  object Boxed
  object Nested { class Deep(val id: Id) }

class Sub extends Scope:
  val own = T.ref(id)

object Use:
  type Mine = Ids.Id
  def main(args: Array[String]): Unit =
    println(T.ref(Ids.id))
    println(T.ref(Ids.same))
    println(T.ref(Ids.Nested.id))
    println(T.ref(Tags.tag))
    println(T.ref(Top.one))
    val scope = Scope()
    println(T.ref(scope.id))
    println(Sub().own)
    println(T.shown(Ids.id))
    println(T.shown(Ids.name))
    println(T.shown(Ids.both))
    println(T.shown(Top.one))

    println(T.direct[Ids.Id])
    println(T.direct[Mine])
    println(T.direct[Ids.Alias])
    println(T.direct[List[Ids.Id]])
    println(T.direct[Ids.Paired[Ids.Id]])
    println(T.direct[Ids.Holder#Inner])
    println(T.direct[Tags.Tag])
    println(T.direct[Top])
    val holder = Ids.Holder(Ids.id)
    println(T.directOf(holder.id))
    println(T.directOf(holder.ids))
    println(T.members[Ids.Holder])
    println(T.directOf(Same.Holder(Same.id).id))
    println(T.directOf(Same.Nested.Deep(Same.id).id))
    println(T.directOf({ import Same.Holder; Holder(Same.id).id }))
    println(T.directOf({ import Same.*; Boxed(id, 1).id }))
    println(T.directOf(new Ids.HolderAlias(Ids.id).id))
    println(T.directOf(new Exports.Holder(Ids.id).id))
    val made = Ids.made
    println(T.directOf(made))
