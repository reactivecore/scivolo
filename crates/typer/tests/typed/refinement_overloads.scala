import language.reflectiveCalls

object Foo {
  val m: ({ def foo(str: String, int: Int): Int }){ def foo(arg: Int): Int } = ???
  val m1 = m
  val n = m1.foo(23)
  val a = m.foo("s", 1)
  val r: ({ def foo(arg: Int): Int }){ def foo(str: String, int: Int): Int } = ???
  val s = r.foo(23)
  val t = r.foo("s", 1)
  val u: ({ def foo(arg: Int): Int }){ def foo(arg: String): Int } = ???
  val v = u.foo("s")
}
