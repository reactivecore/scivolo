import implicitmacros.*

object MacroCalls {
  def main(args: Array[String]): Unit = {
    println(Calls.one)
    println(Calls.pick("s"))
    println(Calls.function(1))
    val f: Int => Nat = Nat.apply
    println(f(1))
    1 match { case Extract(i) => println(i) }
  }
}
