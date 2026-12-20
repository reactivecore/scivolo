import layers.*

@main def divergentlambdas(): Unit =
  println(summon[Show[Box[Box[Tagged[Wrapped]]]]].show)
  println(summon[Show[Box[Box[Tagged[[F[_], A] =>> Wrapped[F, Wrapped[F, A]]]]]]].show)
