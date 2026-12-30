import scala.compiletime.deferred

/** Deferred givens of a trait defined after the classes that implement them. */
trait Show[T] { def show(s: T): String }
given Show[Int] { def show(s: Int) = "i" + s }

class Ints extends Later { type X = Int; def get = 5 }

class Strings extends Later {
  type X = String
  def get = "e"
  override given x: Show[String] = s => s + "!"
}

@main def laterdeferredgivens(): Unit = {
  println(new Ints().shown)
  println(new Strings().shown)
}

trait Later {
  type X
  given x: Show[X] = deferred
  def get: X
  def shown = x.show(get)
}
