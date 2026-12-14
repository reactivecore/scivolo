abstract class Codec[A] {
  type Repr
  def encode(a: A): Option[Repr]
}
object Codec {
  def instance[R, A](f: A => Option[R]): Codec[A] { type Repr = R } = ???
  def option[A](codec: Codec[A]): Codec[Option[A]] = ???
  def int: Codec[Int] = ???
}
case class Schema[T](elems: List[T], name: String = "")

object Test {
  def schema: Schema[?] = Schema(List(1))
  val instance = Codec.instance(Codec.option(Codec.int).encode)
  val expected: Codec[Option[Int]] = Codec.instance(Codec.option(Codec.int).encode)
  def copied = schema.copy(name = "a")
}
