trait Compat[A]:
  def id = "compat"
  inline def isInt: Boolean = inline compiletime.erasedValue[A] match
    case _: Int => true
    case _      => false
  transparent inline def kind: String = inline compiletime.erasedValue[A] match
    case _: Int    => "int"
    case _: String => "string"
    case _         => "other"
  inline def ord: Ordering[A] = compiletime.summonInline[Ordering[A]]
  inline def self: String = id

object Ints extends Compat[Int]:
  override def id = "Ints"
  val called = (isInt, kind, self, ord.compare(1, 2))
  val selected = (this.isInt, this.kind, this.self, this.ord.compare(1, 2))

  object Inner:
    val called = (isInt, kind, self)

  class Nested:
    val called = (isInt, kind, self)

  def local =
    object Strings extends Compat[String]:
      val called = (isInt, kind, self, ord.compare("b", "a"))
    Strings.called

class Strings extends Compat[String]:
  val called = (isInt, kind, self, ord.compare("b", "a"))

@main def inheritedinline(): Unit =
  println(Ints.called)
  println(Ints.selected)
  println(Ints.Inner.called)
  println(new Ints.Nested().called)
  println(Ints.local)
  println(new Strings().called)
