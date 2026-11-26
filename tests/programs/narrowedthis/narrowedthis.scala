//> using scala 3.9.0
import scala.util.{Failure, Try}

trait Meta { def value(name: String): String }

object narrowedthis {
  def meta(v: String): Meta = new Meta {
    def value(name: String): String = {
      class Inner {
        def both: String = {
          val f = () => v + "/" + name
          f()
        }
      }
      new Inner().both
    }
  }

  def calling(v: Int): Meta = new Meta {
    def value(name: String): String = {
      class Inner {
        def x = name.length
        def both = { def g() = v + x; def h() = v + g(); h() }
      }
      new Inner().both.toString
    }
  }

  def lookup(v: Map[String, Int]): Meta = new Meta {
    def value(name: String): String =
      Try(v(name))
        .recoverWith { case _: NoSuchElementException =>
          Try(v(name + "Alt"))
            .recoverWith { case _: NoSuchElementException => Failure(new IllegalArgumentException(name)) }
        }
        .map(_.toString)
        .getOrElse("none")
  }

  def main(args: Array[String]): Unit = {
    println(meta("abc").value("length"))
    println(calling(10).value("abc"))
    val table = Map("a" -> 1, "bAlt" -> 2)
    println(lookup(table).value("a"))
    println(lookup(table).value("b"))
    println(lookup(table).value("c"))
  }
}
