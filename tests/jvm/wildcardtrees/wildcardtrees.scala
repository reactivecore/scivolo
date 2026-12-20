@main def wildcardtrees(): Unit = {
  val a: Any = List(1, 2)
  println(Macros.copy { a match { case l: List[_] => l.size; case _ => 0 } })
  println(Macros.copy { a match { case m: Map[_, _] => m.size; case _: String => 1; case _ => 2 } })
  println(Macros.kinds { a match { case l: List[_] => l.size; case _: String => 1; case x => 2; case _ => 0 } })
}
