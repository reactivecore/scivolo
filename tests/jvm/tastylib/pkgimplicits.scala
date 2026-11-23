package probe {
  trait Names {
    implicit val name: String = "lib"
  }
  package object lib extends Names {
    implicit class Twice(val x: Int) extends AnyVal {
      def twice: Int = x * 2
    }
  }
}

package probe.lib {
  object Inside {
    def f: Int = 3.twice
    def g: String = implicitly[String]
  }
}

package other {
  import probe.lib._

  object Outside {
    def g: Int = 4.twice
  }
}
