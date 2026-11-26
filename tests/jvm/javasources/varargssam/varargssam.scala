package varargssam

@main def varargssam(): Unit = {
  val f: Joiner = (n, parts) => n.toString + parts.mkString
  println(Joiner.call(f))
}
