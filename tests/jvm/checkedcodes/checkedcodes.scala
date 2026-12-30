/** Errors of the code of `typeCheckErrors` in an inline method, one code after another (#1579). */
import scala.compiletime.testing.typeCheckErrors
class Unsafe
class Eff[+E, +A] {
  def orElse[E2, A1 >: A](that: => Eff[E2, A1])(implicit ev: CanFail[E]): Eff[E2, A1] = that
}
object Eff {
  def attempt[A](code: Unsafe ?=> A): Eff[Throwable, A] = new Eff
  def succeed[A](code: Unsafe ?=> A): Eff[Nothing, A] = new Eff
}
sealed abstract class CanFail[-E]
object CanFail extends CanFail[Any] {
  implicit def canFail[E](implicit ev: scala.util.NotGiven[E =:= Nothing]): CanFail[E] = CanFail
}
class W { def n(i: Int): W = this; def m(w: W): W = this }
inline def errors(inline code: String): List[String] = typeCheckErrors(code).map(_.message.linesIterator.next())
@main def checkedcodes(): Unit = {
  println(errors("""val io = Eff.attempt("io"); val uio = Eff.succeed("uio"); io.orElse(uio)"""))
  println(errors("""val io = Eff.attempt("io"); val uio = Eff.succeed("uio"); uio.orElse(io)"""))
  println(typeCheckErrors("""val w = new W; val y = w.n("s"); w.m(y)""").length)
  println(typeCheckErrors("""val w = new W; val y = w.n("s"); w.m(w.m(y))""").length)
  println(typeCheckErrors("""val w = new W; lazy val y = w.n("s"); w.m(y); w.m(y)""").length)
}
