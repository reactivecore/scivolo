package legacy331

import scala.quoted.*

/** Quote patterns as Scala 3.3.1 encodes them. */
object Patterns:
  inline def probe[A]: String = ${ probeImpl[A] }

  def probeImpl[A: Type](using Quotes): Expr[String] =
    val infix = Type.of[A] match
      case '[t *: ts] => "infix " + Type.show[t] + " / " + Type.show[ts]
      case _ => "infix no"
    val list = Type.of[List[A]] match
      case '[List[t]] => "list " + Type.show[t]
      case _ => "list no"
    val either = Type.of[Either[A, Int]] match
      case '[t Either u] => "either " + Type.show[u]
      case _ => "either no"
    Expr(infix + "; " + list + "; " + either)

trait Layer[-In, +E, +Out]

/** A type variable in a contravariant position, approximated from above. */
object Variances:
  inline def types(inline l: Layer[?, ?, ?]): String = ${ impl('l) }

  def impl(l: Expr[Layer[?, ?, ?]])(using Quotes): Expr[String] = l match
    case '{ $l: Layer[in, e, out] } => Expr(s"${Type.show[in]} ${Type.show[e]} ${Type.show[out]}")

trait Show[A]:
  def show(a: A): String

object Show:
  given Show[Int] = a => s"int $a"

final class Maker[A, Ev[_]](val evidence: Ev[A])

trait Makers[Ev[_]]:
  implicit def make[A: Ev]: Maker[A, Ev] = new Maker(implicitly[Ev[A]])

object Maker extends Makers[Show]

/** A reference to `Maker.make`, signed with `Show` where the trait declares `Ev`. */
object Signatures:
  inline def shown: String = ${ impl }

  def made(using m: Maker[Int, Show]): String = m.evidence.show(1)

  def impl(using Quotes): Expr[String] = Expr(made)
