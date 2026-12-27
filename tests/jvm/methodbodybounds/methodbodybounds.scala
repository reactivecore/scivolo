/** `L <: In` in a method body from `M >: L <: I` and `I <: In`. */
final class Sink[-In, +L](val xs: List[L]) {
  def k[In1 <: In, L1 >: L <: In1](x: In1, y: L1): List[In1] = List(x, y)
  def caller[I <: In, M >: L <: I](i: I, m: M): String =
    k(i, m).mkString(",")
}

final class Known[In, L] {
  def ident[I <: In, M >: L <: I](l: L): In = l
  def string[I <: String, M >: L <: I](l: L): String = l
  def lengths[I <: String, M >: L <: I](ls: List[L]): Int = ls.map((s: String) => s.length).sum
  def evidence[M >: L <: In](l: L): In = summon[L <:< In](l)
  def local[M >: L <: In](l: L): In = {
    class Holder { val held: In = l }
    def held = { val h: In = new Holder().held; h }
    held
  }
}

class Box[+A](val s: String)

/** An implicit fits by what its own scope knows: the outer `Box[In]`, not the nearer `Box[L]`. */
class Outer[L, In](b: Box[In]) {
  given x: Box[In] = b
  def param[M >: L <: In](using y: Box[L]): String = summon[Box[In]].s
  def local[M >: L <: In](a: Box[L]): String = {
    given y: Box[L] = a
    summon[Box[In]].s
  }
}

@main def methodbodybounds(): Unit = {
  println(new Sink[Any, Int](List(1)).caller[Any, Int](7, 8))
  val known = new Known[Any, String]
  println(known.ident[String, String]("a"))
  println(known.string[String, String]("b"))
  println(known.lengths[String, String](List("abc", "d")))
  println(known.evidence[String]("e"))
  println(known.local[String]("f"))
  val outer = new Outer[String, Any](new Box("far"))
  println(outer.param[String](using new Box("near")))
  println(outer.local[String](new Box("near")))
}
