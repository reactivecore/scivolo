trait Handler[F[_]]:
  def apply(ctx: String)(implicit d: DummyImplicit): Option[String]

case class DefaultHandler[F[_]](response: (Int, String) => String) extends Handler[F]:
  override def apply(ctx: String)(implicit d: DummyImplicit): Option[String] = Some(response(500, ctx))

object DefaultHandler:
  def apply[F[_]]: Handler[F] = DefaultHandler[F]((code: Int, body: String) => s"$code $body")

case class Custom[F[_]](handler: Option[Handler[F]] = None, n: Int = 1):
  def copied(m: String => String): Custom[F] = copy(handler = Some(DefaultHandler((s, t) => m(t) + s)))
  def some(m: String => String): Option[Handler[F]] = Some(DefaultHandler((s, t) => m(t) + s))
  def direct(m: String => String): Handler[F] = DefaultHandler((s, t) => m(t) + s)

object handlershapes:
  def main(args: Array[String]): Unit =
    println(Custom[List]().copied(_ + "!").handler.get("x"))
    println(Custom[List]().some(_ + "!").get("y"))
    println(Custom[List]().direct(_ + "!")("z"))
