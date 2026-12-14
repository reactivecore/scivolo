// jsoniter-scala: derived codecs, whose macro names java.time classes Scala Native's javalib lacks.
import com.github.plokhotnyuk.jsoniter_scala.core.*
import com.github.plokhotnyuk.jsoniter_scala.macros.*
import java.time.*
import java.util.UUID

enum Colour:
  case Red, Green

sealed trait Shape
case class Circle(r: Double) extends Shape
case class Rect(w: Int, h: Int) extends Shape
case object Dot extends Shape

case class Tree(value: Int, children: List[Tree])

case class Event(id: UUID, at: Instant, day: LocalDate, lasts: Duration, price: BigDecimal, n: BigInt, note: Option[String])

case class Collections(list: List[Int], set: Set[Long], map: Map[String, Int], array: Array[Int], pair: (Int, String))

object JsoniterMain:
  given JsonValueCodec[Event] = JsonCodecMaker.make
  given JsonValueCodec[Collections] = JsonCodecMaker.make
  given JsonValueCodec[List[Shape]] = JsonCodecMaker.make
  given JsonValueCodec[Colour] = JsonCodecMaker.makeWithoutDiscriminator
  given JsonValueCodec[Tree] = JsonCodecMaker.make(CodecMakerConfig.withAllowRecursiveTypes(true))

  def echo[T: JsonValueCodec](json: String): Unit = println(writeToString(readFromString[T](json)))

  def main(args: Array[String]): Unit =
    echo[Event]("""{"id":"00000000-0000-0001-0000-000000000002","at":"2026-12-14T10:00:00Z","day":"2026-12-14","lasts":"PT1H30M","price":1.10,"n":12345678901234567890}""")
    echo[Collections]("""{"list":[1,2],"set":[3],"map":{"x":1},"array":[1,2],"pair":[1,"two"]}""")
    echo[List[Shape]]("""[{"type":"Circle","r":1.5},{"type":"Rect","w":1,"h":2},{"type":"Dot"}]""")
    echo[Colour](""""Green"""")
    echo[Tree]("""{"value":1,"children":[{"value":2}]}""")
