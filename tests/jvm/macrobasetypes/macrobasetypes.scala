import macrobasetypes.*

class Yes extends Scoped[Int]
class No

class Abstracts[A, S <: Scoped[A], F[_], G[X] <: Scoped[X]] {
  type M
  type N <: M
  type P >: Yes
  def own: List[String] =
    List(Macros.scoped[A], Macros.scoped[S], Macros.scoped[F[A]], Macros.scoped[G[A]], Macros.scoped[M])
  def more[B, C <: B, D <: No]: List[String] =
    List(Macros.scoped[N], Macros.scoped[P], Macros.scoped[C], Macros.scoped[D], Macros.scoped[B & S], Macros.scoped[this.type])
}

@main def macrobasetypesMain(): Unit = {
  println(Macros.scoped[Yes])
  println(Macros.scoped[No])
  println(Macros.scoped[Yes & No])
  println(Macros.scoped[No & Yes])
  println(Macros.scoped[Yes | No])
  println(Macros.scoped[Yes | Scoped[String]])
  println(Macros.scoped[No { def a: Int }])
  println(Macros.scoped[1])
  println(Macros.scoped[Array[Int]])
  println(Macros.scoped[Nothing])
  println(Macros.scoped[Null])
  println(Macros.ask[String])
  val abstracts = new Abstracts[Int, Yes, List, Scoped] { type M = Int; type N = Int; type P = Yes }
  abstracts.own.foreach(println)
  abstracts.more.foreach(println)
  println(Macros.scopedLambda[Scoped])
  println(Macros.scopedLambda[[X] =>> Scoped[List[X]]])
  println(Macros.scopedLambda[[X] =>> Yes])
  println(Macros.scopedLambda[List])
}
