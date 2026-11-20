import play.api.libs.json.*

case class P(a: Int, b: String)

@main def jsonMain(): Unit = {
  implicit val f: OFormat[P] = Json.format[P]
  println(Json.toJson(P(1, "x")))
}
