package lambdaresultoverrides

trait Ox:
  private[lambdaresultoverrides] def asNoErrorMode: OxError[Nothing, [T] =>> T]
  def mapped[A](a: A): OxError[A, [T] =>> List[T]]

case class OxError[E, F[_]](name: String) extends Ox:
  override private[lambdaresultoverrides] def asNoErrorMode: OxError[Nothing, [T] =>> T] =
    this.asInstanceOf[OxError[Nothing, [T] =>> T]]
  override def mapped[A](a: A): OxError[A, [T] =>> List[T]] =
    OxError[A, [T] =>> List[T]](name + a)

object Main:
  def main(args: Array[String]): Unit =
    println(OxError[Int, List]("a").asNoErrorMode)
    println(OxError[Int, List]("b").mapped(1))
