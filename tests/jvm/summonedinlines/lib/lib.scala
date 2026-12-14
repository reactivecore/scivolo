package lib

import scala.compiletime.{erasedValue, error}
import scala.quoted.*

trait Codec[T]:
  def name: String
trait Low:
  given fallback[T]: Codec[List[T]] = new Codec[List[T]] { def name = "fallback" }
  given option[T]: Codec[Option[T]] = new Codec[Option[T]] { def name = "option" }
object Codec extends Low:
  inline def pick[T]: String = inline erasedValue[T] match
    case _: String => "string"
    case _: Int    => "int"
  inline given derived[T]: Codec[List[T]] = new Codec[List[T]] { def name = pick[T] }
  inline given failing[T]: Codec[Option[T]] = new Codec[Option[T]]:
    def name: String = error("no name")
    override def toString: String = error("no text either")

object Macros:
  inline def codecName[T]: String = ${ codecNameImpl[T] }
  def codecNameImpl[T: Type](using Quotes): Expr[String] =
    Expr.summon[Codec[T]] match
      case Some(codec) => '{ $codec.name }
      case None        => Expr("none")
