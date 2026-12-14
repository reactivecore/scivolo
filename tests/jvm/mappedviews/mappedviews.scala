import scala.collection.immutable.ListMap

trait Encoder[A]:
  def apply(a: A): String
object Encoder:
  given Encoder[Int] = _.toString

def obj(fields: (String, String)*): String = fields.map((k, v) => s"$k=$v").mkString("{", ",", "}")

object mappedviews:
  implicit def encodeListMap[V: Encoder]: Encoder[ListMap[String, V]] = { case m: ListMap[String, V] =>
    val properties = m.view.map { case (k, v) => k -> implicitly[Encoder[V]].apply(v) }.toList
    obj(properties*)
  }

  def main(args: Array[String]): Unit =
    println(summon[Encoder[ListMap[String, Int]]].apply(ListMap("a" -> 1, "b" -> 2)))
    val mapped: List[(String, Int)] = List("a" -> 1).toMap.view.map((k, v) => k -> (v + 1)).toList
    println(mapped)
    println(Map("x" -> 1).view.map((k, v) => v -> k).toMap.apply(1).length)
    for (k, v) <- Map(1 -> "one").view.map((k, v) => k -> v.length) do println(k + v)
