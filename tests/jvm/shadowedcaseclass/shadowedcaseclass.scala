trait Path[T]:
  type Child[X] = List[X]

object Path:
  case class Child[T](value: T) extends Path[T]

@main def shadowedcaseclass =
  val c = Path.Child(1)
  println(c.copy(value = 2))
  println(Path.Child.unapply(c).value)
