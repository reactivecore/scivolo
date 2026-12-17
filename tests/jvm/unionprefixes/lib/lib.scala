package unionlib

trait Types:
  class Reader[T](val name: String)

trait Pickle[T] extends Types

trait Readers extends Types:
  def other: Pickle[?]
  def both(b: Boolean) =
    val o = other
    Seq(if b then new Reader[Int]("this") else new o.Reader[Int]("other"))
  inline def inlined(b: Boolean) =
    val o = other
    Seq(if b then new Reader[Int]("this") else new o.Reader[Int]("other"))
