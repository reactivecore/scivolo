/** Outside its object an opaque type in a class of the object is not its alias to `summonFrom`, however the class is named. */
import scala.compiletime.{erasedValue, summonFrom, summonInline}
import scala.deriving.Mirror

object Ids:
  opaque type Id = Int
  class Holder(val id: Id)
  class Boxed[X](val id: Id, val x: X)
  type Alias = Holder
  type BoxedAlias[X] = Boxed[X]
  case class Entry(id: Id)
  val EntryValue = Entry
  object Nested { class Deep(val id: Id) }
  def mk: Id = 1
  class Paired(val id: Id)
  object Paired
  enum Choice { case Known(id: Id); case Unknown }

object Exported { export Ids.{BoxedAlias, Holder, Paired as Pair} }

package object units:
  opaque type Meter = Int
  def meter: Meter = 1
  implicit class Ops(m: Meter) { def same: Meter = m }

inline def kind[X]: String = summonFrom { case _: (X =:= Int) => "Int"; case _ => "other" }
inline def kindOf[X](x: X): String = kind[X]
inline def known(using m: Mirror.SumOf[Ids.Choice]): String = inline erasedValue[m.MirroredElemTypes] match
  case _: (k *: _) => first[k](using summonInline[Mirror.ProductOf[k]])
inline def first[P](using m: Mirror.ProductOf[P]): String =
  inline erasedValue[m.MirroredElemTypes] match { case _: (x *: _) => kind[x] }

@main def opaqueholders(): Unit =
  println(kindOf(Ids.Holder(Ids.mk).id) + " " + kindOf(new Ids.Holder(Ids.mk).id))
  println(kindOf(Ids.Boxed(Ids.mk, "").id) + " " + kindOf(Ids.Nested.Deep(Ids.mk).id))
  println(kindOf(new Ids.Alias(Ids.mk).id) + " " + kindOf(Exported.Holder(Ids.mk).id))
  println({ import Ids.*; kindOf(Holder(mk).id) })
  println(kindOf(Ids.EntryValue(Ids.mk).id) + " " + kindOf(new Exported.BoxedAlias(Ids.mk, "").id))
  println(kindOf(Exported.Pair(Ids.mk).id) + " " + known + " " + { import units.*; kindOf(meter.same) })
