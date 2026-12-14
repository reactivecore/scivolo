trait Handler[F[_]]:
  def apply(ctx: String)(implicit d: DummyImplicit): Option[String]

case class DefaultHandler[F[_]](response: (Int, String) => String) extends Handler[F]:
  override def apply(ctx: String)(implicit d: DummyImplicit): Option[String] = Some(response(500, ctx))

object DefaultHandler:
  def apply[F[_]]: Handler[F] = DefaultHandler[F]((code: Int, body: String) => s"$code $body")

trait Reader[A]:
  def apply(s: String): String

object Named:
  def make[A]: Reader[A] = s => s"reader of $s"
  def make[A](n: Int): String = s"number $n"

object resultapplies:
  def main(args: Array[String]): Unit =
    println(DefaultHandler[List].apply("boom"))
    println(DefaultHandler[List]((c, b) => s"$b: $c").apply("x"))
    println(Named.make[Int](1))
    println(Named.make[Int]("text"))
