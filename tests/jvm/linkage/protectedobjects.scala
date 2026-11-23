package protectedobjects {
  package a {
    class Base {
      protected var count: Int = 0
      protected def bump(n: Int): Int = { count += n; count }
    }
  }
  package b {
    object O extends a.Base {
      object In { def f: Int = { count = 3; bump(1) } }
    }
  }
  object Main {
    def main(args: Array[String]): Unit = println(b.O.In.f)
  }
}
