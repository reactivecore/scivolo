trait Show[T] { def show(t: T): String }
trait G { def go: String }
class Holder[T](other: => Holder[T])(implicit ev: Show[T]) {
  def make(t: T): String = new G {
    val commons: Holder[T] = other
    import commons.*
    def go: String = implicitly[Show[T]].show(t)
  }.go
}
object Test {
  val a: Show[Int] = i => s"a$i"
  val b: Show[Int] = i => s"b$i"
  lazy val hb: Holder[Int] = new Holder[Int](hb)(using b)
  def main(args: Array[String]): Unit = println(new Holder[Int](hb)(using a).make(1))
}
