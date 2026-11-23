class G[T](val a: T) extends AnyVal

object Singletonbounds:
  val x: String = "x"

  def three[T <: 3](g: G[T]): G[T] = g
  def plain[T <: 3](t: T): T = t
  def threes[T <: 3](ts: Array[T]): Array[T] = ts
  def strings[T <: "s"](ts: Array[T]): Array[T] = ts
  def paths[T <: x.type](ts: Array[T]): Array[T] = ts
  def selves[T <: this.type](ts: Array[T]): Array[T] = ts

  def main(args: Array[String]): Unit =
    println(three(new G[3](3)).a)
    println(plain[3](3))
    println(threes(Array[3](3)).length)
    println(strings(Array["s"]("s")).length)
    println(paths(Array[x.type](x)).length)
    println(selves[this.type](null) == null)
    for name <- List("three", "plain", "threes", "strings", "paths", "selves") do
      val m = getClass.getMethods.find(_.getName == name).get
      println(m)
      println(m.toGenericString)
