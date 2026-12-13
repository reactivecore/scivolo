import macrolib.OwnedFills.*
import scala.compiletime.summonInline

trait Default[T]:
  def value: T

given Default[Int]:
  def value = 7

inline def default[T]: T = summonInline[Default[T]].value

@main def ownedFills(): Unit =
  println((shared, sharedTree, sharedQuote))
  println(sharedArg { class C(val n: Int) { def m = n + 1 }; val c = new C(20); val f = () => c.m; f() })
  println(sharedArg { List(1, 2, 3).map { x => val y = x + 1; lazy val z = y * 2; z }.sum })
  println(sharedArg(default[Int]))
  println(sharedArg {
    Option(4) match
      case Some(n) if n > 3 =>
        def down(k: Int): Int = if k == 0 then n else down(k - 1)
        down(3)
      case _ => 0
  })
  println(sharedArg(shared))
  println(changedSymbols)
  println(changedDefinitions)
  println(filledDefinitions { val i = 4; i + 1 })
