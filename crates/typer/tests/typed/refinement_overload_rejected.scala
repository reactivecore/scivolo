class C { def apply(x: Any): Int = 1 }

object Test:
  val c: C { def apply(x: String): Int } = new C
  val d: C { def apply(x: Any): Int } = new C
