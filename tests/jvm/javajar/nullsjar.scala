//> using options -Yexplicit-nulls

import nulls.Nulls

object NullsJar:
  val sure = Nulls.sure("x")
  val jetSure = Nulls.jetSure()
  val maybe = Nulls.maybe()
  val jetMaybe = Nulls.jetMaybe()
  val field = Nulls.field
  val plain = Nulls.plain()

  def main(args: Array[String]): Unit =
    val s: String = sure
    val j: String = jetSure
    println(s.length + j.length)
    println(maybe == null && jetMaybe == null && field == null)
    println(plain)
