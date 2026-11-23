package probe {
  package object lib {
    implicit class Twice(val x: Int) extends AnyVal {
      def twice: Int = x * 2
    }
  }
}

package probe.lib {
  object Inside {
    def f: Int = 3.twice
  }
}

package other {
  import probe.lib._

  object Outside {
    def g: Int = 4.twice
  }
}
