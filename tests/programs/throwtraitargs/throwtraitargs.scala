trait T(val a: Int, val b: Int)
class C extends T(b = throw new RuntimeException("boom"), a = 2)

trait U(val s: String, val n: Long)
class D extends U(n = if true then throw new IllegalStateException("late") else 1L, s = "s")

@main def throwtraitargs(): Unit =
  try println(new C) catch { case e: RuntimeException => println(e.getMessage) }
  try println(new D) catch { case e: IllegalStateException => println(e.getMessage) }
