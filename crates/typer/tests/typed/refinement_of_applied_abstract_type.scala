final class Headers(val headers: List[String]) extends AnyVal:
  def removePayloadHeaders: Headers = new Headers(headers.filterNot(_ == "len"))

trait Message[F[_]] { self =>
  type SelfF[F2[_]] <: Message[F2] { type SelfF[F3[_]] = self.SelfF[F3] }
  type Self = SelfF[F]

  def headers: Headers
  def change(headers: Headers): Self
  def withBody(body: List[F[Byte]]): Self = change(headers)
  def transformHeaders(f: Headers => Headers): Self = change(f(headers))
  def withEmptyBody: Self = withBody(Nil).transformHeaders(_.removePayloadHeaders)
}

final case class Request[F[_]](headers: Headers) extends Message[F]:
  type SelfF[F0[_]] = Request[F0]
  def change(headers: Headers): Request[F] = copy(headers = headers)

object Main:
  def main(args: Array[String]): Unit =
    println(Request[Option](new Headers(List("a", "len"))).withEmptyBody.headers.headers)
