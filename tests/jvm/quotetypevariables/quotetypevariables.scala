class Show[A] extends Consumer[A]
class Invariant[A]
case class Person(name: String, age: Int)

@main def quotetypevariables(): Unit = {
  println(Macros.consumed(new Show[String]))
  println(Macros.consumed(1))
  println(Macros.option(Option(List(1))))
  println(Macros.option(Option("a")))
  println(Macros.pair((Map(1 -> "a"), List(1))))
  println(Macros.pair((Map("a" -> 1), List("b"))))
  println(Macros.element[List[Int]])
  println(Macros.element[List[String]])
  println(Macros.applied[Option[Int]])
  println(Macros.applied[Invariant[Int]])
  println(Macros.wrapped[(Wrap[Option], Option[Int])])
  println(Macros.wrapped[Wrap[Invariant]])
  println(Macros.wrapped[Some[Int]])
  println(Macros.wrapped[Option[Int]])
  println(Macros.fields[Person])
  println(Macros.fields[String])
}
