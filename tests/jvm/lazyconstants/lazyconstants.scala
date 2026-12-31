// Lazy values and givens of a constant type, whose code runs at most once and never early.

def said[A](text: String, value: A): A = { println(text); value }

object Ones {
  given one: 1 = { said("given", ()); 1 }
  final lazy val two: 2 = { said("final lazy", ()); 2 }
  lazy val three: 3 = { said("lazy", ()); 3 }
  def touch(): Unit = println("object")
}

class Fours {
  given four: 4 = { said("class given", ()); 4 }
  final lazy val five: 5 = { said("class final lazy", ()); 5 }
  final val six: 6 = { said("class final", ()); 6 }
}

trait Sevens {
  given seven: 7 = { said("trait given", ()); 7 }
  final lazy val eight: "eight" = { said("trait final lazy", ()); "eight" }
  final val nine: 9 = { said("trait final", ()); 9 }
}

class Mixed extends Sevens

// Constant types behind an alias, a singleton type and a type argument.

type Ten = 10

class Aliased[A <: Int](value: A) {
  final lazy val ten: Ten = { said("alias", ()); 10 }
  final lazy val param: A = { said("parameter", ()); value }
  given eleven: Ones.two.type = { said("singleton", ()); Ones.two }
}

@main def lazyconstants(): Unit = {
  Ones.touch()
  println(Ones.one + Ones.two)
  println(Ones.three)

  val fours = Fours()
  println("made")
  println(fours.four + fours.five + fours.six)

  val mixed = Mixed()
  println("made")
  println(s"${mixed.seven} ${mixed.eight} ${mixed.nine}")

  val aliased = Aliased[12](12)
  println(aliased.ten)
  println(aliased.param)
  println(aliased.eleven)
}
