trait Show[T] { def show(t: T): String }
class Holder[T](implicit ev: Show[T]) { self =>
  def make: AnyRef = new AnyRef {
    val commons: self.type = self
    import commons.*
    def go(t: T): String = implicitly[Show[T]].show(t)
  }
}
object Test {
  given Show[Int] = _.toString
  def main(args: Array[String]): Unit = println(new Holder[Int].make)
}
