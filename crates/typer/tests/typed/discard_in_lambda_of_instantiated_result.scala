import scala.collection.mutable.ListBuffer

sealed trait Parameter
final case class Max(n: Long) extends Parameter
final case class Extension(ext: (String, Option[String])) extends Parameter

object Main:
  def main(args: Array[String]): Unit =
    val all: List[Parameter] = List(Max(1), Extension(("a", None)))
    var max: Option[Long] = None
    val extension: ListBuffer[(String, Option[String])] = ListBuffer.empty
    all.foldLeft(()) { (_, ka) =>
      ka match {
        case Max(n) => if (max.isEmpty) max = Some(n) else ()
        case Extension(p) => extension.append(p)
      }
    }
    println((max, extension))
