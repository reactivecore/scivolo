// References that are replaced by constants: through super, and before the definition is complete.

class Constants {
  final lazy val six: 6 = 6
  given seven: 7 = 7
  final val four = 4
  inline val two = 2
  protected final val text = "text"
}

class Direct extends Constants {
  def lazily: Int = super.six + super.seven
  def strictly: Int = super.four + super.two
  class Nested { def outer: String = Direct.super.text }
}

trait Mixed extends Constants {
  def all: Int = super.six + super.seven + super.four + super.two
}

trait Holder {
  val five: 5 = 5
  final val name = "name"
}

@main def constantreferences(): Unit = {
  val direct = Direct()
  println(direct.lazily)
  println(direct.strictly)
  println(new direct.Nested().outer)
  println((new Constants with Mixed).all)

  val holder: Holder = new Holder {
    println(holder.five)
    println(holder.name)
  }
  println(later)
  val between = 1
  inline val later = 8
  println(between + later)
}
