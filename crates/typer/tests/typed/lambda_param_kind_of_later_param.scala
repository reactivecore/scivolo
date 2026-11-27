abstract class LambdaParamKindOfLaterParam {
  type T[M[X] <: Bound[X], Bound[X]]
  val x: T[scala.collection.mutable.Stack, Iterable]
  type U[M[X] <: Bound[X], Bound[X]] = M[Int]
  val y: U[List, Seq]
}
