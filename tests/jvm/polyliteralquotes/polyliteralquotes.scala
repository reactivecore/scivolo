@main def polyliteralquotes(): Unit = {
  printed
  println(second)
  println(wrapped)
  println(swapped)
  println(bound)
  println(argument("x"))
  println(argument(List(1).map(i => i + 1)))
  println(converted)
  println(higherKinded)
  println(curried)
  println(singleton)
}
