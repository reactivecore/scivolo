//> using options -Yexplicit-nulls
import java.util.function.Supplier

object JavaWildcardResults {
  def direct(s: Supplier[?]) = s.get()
  def viaVal(s: Supplier[?]) =
    val x = s.get()
    x
  def id[B](b: B): B = b
  def viaId(s: Supplier[?]) = id(s.get())
  def mapped(l: List[Supplier[?]]) = l.map(_.get())
  def mappedNamed(l: List[Supplier[?]]) = l.map(s => s.get())
  def bounded(l: List[Supplier[? <: Number]]) = l.map(_.get())
  def enums(l: List[Enum[?]]) = l.map(_.getDeclaringClass())
  class C[T <: AnyRef](val get: T)
  def scalaBounded(l: List[C[?]]) = l.map(_.get)
  type Al = CharSequence
  class E[T <: Al](val get: T)
  def aliasBounded(l: List[E[?]]) = l.map(_.get)
  class D[-T >: String]:
    def self: D[T] = this
  def contravariant(l: List[D[?]]) = l.map(_.self)
  class H[A, B <: List[A]](val get: B)
  def siblingBounded(l: List[H[Int, ?]]) = l.map(_.get)
  class M[A, B <: A](val get: B)
  def siblingWildcard(l: List[M[String, ? <: CharSequence]]) = l.map(_.get)
  def lowerBounded(l: List[Supplier[? >: String]]) = l.map(_.get())
}
