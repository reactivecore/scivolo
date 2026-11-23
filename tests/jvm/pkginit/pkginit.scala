package probe {
  trait Base {
    implicit val inheritedName: String = { println("inherited init"); "inh" }
  }
  package object lib extends Base {
    println("lib init")
    implicit class Twice(val x: Int) extends AnyVal {
      def twice: Int = x * 2
    }
    implicit val depth: Int = { println("depth init"); 7 }
    implicit def conv(s: Boolean): Long = if (s) 1L else 0L
  }
  package lib {
    package object inner {
      println("inner init")
      implicit val innerDouble: Double = 2.5
    }
    package inner {
      object Deep {
        def show(implicit d: Double, i: Int, s: String): String = s"$d $i $s"
        def run(): Unit = {
          println("deep before")
          println(show)
          val l: Long = true
          println(l + 3.twice)
        }
      }
    }
  }
}

package probe.lib {
  object Inside {
    def need(implicit i: Int, s: String): String = s"$i $s"
    def run(): Unit = {
      println("inside before")
      println(need)
      println(3.twice)
    }
  }
}

package other {
  import probe.lib._

  object Outside {
    def run(): Unit = {
      println("outside before")
      println(4.twice)
      println(implicitly[Int])
    }
  }
}

object Pkginit {
  def main(args: Array[String]): Unit = {
    other.Outside.run()
    probe.lib.Inside.run()
    probe.lib.inner.Deep.run()
  }
}
