final class MethodBodyBounds[In, L] {
  def caller[I <: In, M >: L <: I](l: L): In = l
  def closure[I <: In, M >: L <: I](l: L): () => In = () => l
  def localInferred[I <: In, M >: L <: I](l: L): In = { def inner = { val x: In = l; x }; inner }
  def polyValue: [M >: L <: In] => L => In = [M >: L <: In] => (l: L) => l
  def polyInferred: Any = [M >: L <: In] => (l: L) => { val x: In = l; x }
  def innerMethod(l: L): Int = { def g[M >: L <: In] = { val x: In = l; x }; 1 }
  def innerClass(l: L): Int = { class K { def g[M >: L <: In]: In = l }; 1 }
}

trait ClassBounds[In, L, M >: L <: In] {
  def l: L
  def x: In = l
  val y: () => In = () => l
}

object MethodBounds {
  def inferred[In, L, M >: L <: In](l: L) = { val x: In = l; x }
  def concrete[I, M >: Int <: I]: I = 1
  def upper[L, M >: L <: String](l: L): String = l
  def localClass[In, L, M >: L <: In](l: L): In = { class K { val y: In = l }; new K().y }
  def argument[In, L, M >: L <: In](f: In => Int, x: L): Int = f(x)
  def list[In, L, M >: L <: In](l: List[L]): List[In] = l
  def elements[In, L, M >: L <: In](l: L): List[In] = List(l)
  def branches[In, L, M >: L <: In](l: L, i: In, b: Boolean): In = if b then l else i
  def block[In, L, M >: L <: In](l: L): In = { println(1); l }
  def invariant[A, B, M >: A <: B, N >: B <: A](a: Array[A]): Array[B] = a
  def newInstance[In, L, M >: L <: In](l: L, a: Array[In]): Unit = { a(0) = l; var x: In = l; x = l }
  def cases[In, L, M >: L <: In](l: L, o: Option[L]): In = o match { case Some(x) => x; case None => l }
  extension [In, L, M >: L <: In](l: L) def up: In = l
}
