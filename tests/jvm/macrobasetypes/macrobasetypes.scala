import macrobasetypes.*

class Yes extends Scoped[Int]
class No

@main def macrobasetypesMain(): Unit = {
  println(Macros.scoped[Yes])
  println(Macros.scoped[No])
  println(Macros.scoped[Yes & No])
  println(Macros.scoped[No & Yes])
  println(Macros.scoped[Yes | No])
  println(Macros.scoped[Yes | Scoped[String]])
  println(Macros.scoped[No { def a: Int }])
  println(Macros.scoped[1])
  println(Macros.scoped[Array[Int]])
  println(Macros.scoped[Nothing])
  println(Macros.scoped[Null])
  println(Macros.ask[String])
}
