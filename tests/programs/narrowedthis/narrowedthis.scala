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

  def twoInstances(v: Int): Meta = new Meta {
    def value(name: String): String = {
      class Inner { def x = 1; def both = { def g() = { def h() = v; h() + x }; g() } }
      new Inner().both.toString
    }
  }

  def twoInstancesDeep(v: Int, w: Int): Meta = new Meta {
    def value(name: String): String = {
      class Inner {
        def x = name.length
        def both = {
          def g() = {
            def h() = { def k() = v; k() + w }
            def j() = h() + x
            j() + h()
          }
          g()
        }
      }
      new Inner().both.toString
    }
  }

  def twoInstancesVar(start: Int): Meta = {
    var v = start
    new Meta {
      def value(name: String): String = {
        class Inner { def x = 1; def both = { def g() = { def h() = { v += 1; v }; h() + h() + x }; g() } }
        (new Inner().both + v).toString
      }
    }
  }

  def twoInstancesLambdas(v: Int): Meta = new Meta {
    def value(name: String): String = {
      class Inner {
        def x = 1
        def both = {
          def g() = { def h() = v; List(1, 2).map(i => h() + i).sum + x }
          def k() = { def h() = v; List(1, 2).map(i => h() + i + x).sum }
          g() + k()
        }
      }
      new Inner().both.toString
    }
  }

  def twice(n: => Int): Int = n + n

  def twoInstancesByName(v: Int): Meta = new Meta {
    def value(name: String): String = {
      class Inner { def x = 1; def both = { def g() = { def h() = v; twice(h() + x) }; g() } }
      new Inner().both.toString
    }
  }

  def twoInstancesNested(v: Int): Meta = new Meta {
    def value(name: String): String = {
      class Inner {
        def x = 1
        def both = {
          def h(): Int = { def k() = v + x; v + k() }
          def g(p: Int) = { def r() = v + p; r() + x }
          h() + g(5)
        }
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
    println(twoInstances(41).value("a"))
    println(twoInstancesDeep(10, 100).value("a"))
    println(twoInstancesVar(10).value("a"))
    println(twoInstancesLambdas(41).value("a"))
    println(twoInstancesByName(20).value("a"))
    println(twoInstancesNested(10).value("a"))
    val table = Map("a" -> 1, "bAlt" -> 2)
    println(lookup(table).value("a"))
    println(lookup(table).value("b"))
    println(lookup(table).value("c"))
  }
}
