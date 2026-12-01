import upickle.default.*

final case class Address(city: String, zip: Option[String]) derives ReadWriter
final case class Person(name: String, age: Int, addresses: List[Address]) derives ReadWriter

sealed trait Shape derives ReadWriter
final case class Circle(r: Double) extends Shape
final case class Rect(w: Double, h: Double) extends Shape

object UpickleMain:
  def main(args: Array[String]): Unit =
    val p = Person("Ann", 30, List(Address("Berlin", Some("10115")), Address("Rome", None)))
    val s = write(p)
    println(s)
    println(read[Person](s) == p)
    println(write(List[Shape](Circle(1.5), Rect(1, 2))))
    println(read[Map[String, Seq[Int]]]("""{"a":[1,2],"b":[]}"""))
    println(writeBinary(p).length)
