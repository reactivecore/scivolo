import layers.*

@main def divergentlambdas(): Unit =
  println(new Tagged[Wrapped] != null)
  println(summon[Show[Box[Box[Tagged[Wrapped]]]]].show)
  println(summon[Show[Box[Box[Tagged[[F[_], A] =>> Wrapped[F, Wrapped[F, A]]]]]]].show)
