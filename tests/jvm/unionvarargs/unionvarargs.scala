inline def chars(inline texts: CharSequence*): java.util.List[CharSequence] =
  java.util.Arrays.asList[CharSequence](texts*)

@main def unionvarargs(): Unit =
  val ints: Seq[Int] = List(1, 2)
  val strings = List("x", "y")
  println(String.format("%s-%s", (if ints.isEmpty then ints else strings)*))
  println(String.format("%s-%s", (if ints.isEmpty then strings else ints)*))
  println(java.util.Arrays.asList[Any]((if ints.isEmpty then strings else ints)*))
  val wildcard: Array[? <: String] = Array("a", "b")
  println(chars(wildcard*))
