//> using scala 3.9.0

/** An inline method of a class, called through paths to objects that give its abstract type
  * an opaque alias, selects the objects' own members, and loads a prefix object with opaque
  * types, which initializes it.
  */
abstract class Api:
  type Label
  inline def withLabel[T](inline body: Label => T): T = body(mk)
  def mk: Label
  def show(l: Label): String

object Outer:
  println("init Outer")
  opaque type Tag = String
  object Impl extends Api:
    opaque type Label = Long
    def mk: Label = 42L
    def show(l: Label): String = s"label $l"

class Holder:
  object impl extends Api:
    opaque type Label = Int
    def mk: Label = 7
    def show(l: Label): String = s"held $l"

object Paths:
  val holder = new Holder

@main def opaqueprefix(): Unit =
  println("start")
  println(Outer.Impl.withLabel(l => Outer.Impl.show(l)))
  val h = new Holder
  println(h.impl.withLabel(l => h.impl.show(l)))
  println(Paths.holder.impl.withLabel(l => Paths.holder.impl.show(l)))
