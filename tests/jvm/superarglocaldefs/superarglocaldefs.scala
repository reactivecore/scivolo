class SuperArgLocalPar(x: => Int) { def get = x }

class SuperArgLocalLazy(n: Int) extends SuperArgLocalPar({
  def loc(i: Int): Int = if i == 0 then n else loc(i - 1)
  class In { def v = { lazy val z = loc(3); z } }
  new In().v
})

class SuperArgLocalCall(n: Int) extends SuperArgLocalPar({
  def loc(i: Int): Int = if i == 0 then n else loc(i - 1)
  class In { def v = loc(2) }
  new In().v
})

object superarglocaldefs:
  def main(args: Array[String]): Unit =
    println(new SuperArgLocalLazy(5).get)
    println(new SuperArgLocalCall(7).get)
