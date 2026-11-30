object O { opaque type A = List[B]; opaque type B = List[A] }
object P { opaque type A <: List[B] = List[B]; type B = Seq[A] }
object Q { class C[X]; opaque type A >: Null <: C[A] = Null; val x: A = null }
class R { opaque type A = List[B]; type B = Option[S.X]; opaque type C = Option[D]; type D = Option[C] }
object S { type X = R#A }
trait T { opaque type A = List[B]; type B = List[A] }
object U { type B = List[A]; opaque type A = List[B] }
object V { opaque type A = Int; type B = List[A]; opaque type C = List[B]; def f(a: A): B = Nil }
object W { val y: O.A = ??? }
