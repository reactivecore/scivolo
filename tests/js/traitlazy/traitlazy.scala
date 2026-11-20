trait Cached {
  lazy val size: Int = "abc".length
}

class Holder extends Cached

object Traitlazy {
  def main(args: Array[String]): Unit = println(new Holder().size)
}
