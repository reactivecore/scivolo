package lib

import scala.quoted.*

trait SchemaType[T]
case class Product[T](fields: List[String]) extends SchemaType[T]
case class Schema[T](schemaType: SchemaType[T])

object Macros:
  inline def schema[T]: Schema[T] = ${ schemaImpl[T] }
  def schemaImpl[T: Type](using Quotes): Expr[Schema[T]] =
    '{ Schema[T](schemaType = ${ product[T] }) }
  def product[T: Type](using Quotes): Expr[Product[T]] =
    import quotes.reflect.*
    val fields = TypeRepr.of[T].typeSymbol.caseFields.map(_.name)
    '{ Product(${ Expr(fields) }) }
