import play.api.libs.json.*

case class Q(a: Int, b: Option[String])

@main def optionalMain(): Unit = {
  implicit val f: OFormat[Q] = Json.format[Q]
  println(Json.toJson(Q(1, Some("x"))))
  println(Json.toJson(Q(2, None)))
}
