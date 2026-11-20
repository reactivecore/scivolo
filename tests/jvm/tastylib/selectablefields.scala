import selectablelib.*

case class P(a: String, b: String)
case class Row(id: Int, label: Option[String])

@main def SelectableFields(): Unit = {
  val s = new Simple[P] {}
  println(s.a)
  val p = Path[Option[Row]]("row.")
  val id: Col[Int] = p.id
  val label: Col[String] = p.label
  println(id.name + " " + label.name)
}
