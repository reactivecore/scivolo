import scala.quoted.*

object PathTags {
  inline def show[A](a: A): String = ${ showMacro[A]('a) }

  class Field(using Quotes)(val tpe: Type[?]) {
    type FieldType
    def typed: Type[FieldType] = tpe.asInstanceOf[Type[FieldType]]
  }

  def showMacro[A](a: Expr[A])(using Quotes, Type[A]): Expr[String] = {
    val fields = List(Field(Type.of[A]))
    val shown = fields.map { field =>
      given Type[field.FieldType] = field.typed
      val x = a.asExprOf[field.FieldType]
      '{ $x.toString }
    }
    shown.head
  }

  case class Aliased[F](tpe: Type[F]) {
    type FieldType = F
  }

  inline def aliased[A](a: A): String = ${ aliasedMacro[A]('a) }

  def aliasedMacro[A](a: Expr[A])(using Quotes, Type[A]): Expr[String] = {
    val fields: List[Aliased[?]] = List(Aliased(Type.of[A]))
    val shown = fields.map { field =>
      given Type[field.FieldType] = field.tpe
      val x = a.asExprOf[field.FieldType]
      '{ val y: field.FieldType = $x; y.toString }
    }
    shown.head
  }
}
