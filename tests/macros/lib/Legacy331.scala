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
