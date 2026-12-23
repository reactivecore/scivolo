import scala.quoted.*

object Lib {
  inline def listOf[T](using Type[T], Quotes): String =
    Type.show[List[T]]
  inline def mapOf[T](using Type[T], Quotes): String =
    Type.show[Map[T, List[T]]]
  inline def emptyOf[T](using Type[T], Quotes): Expr[List[T]] =
    '{ List.empty[T] }
  inline def optionOfListOf[T](using Type[T], Quotes): String =
    optionOf[List[T]]
  inline def optionOf[U](using Type[U], Quotes): String =
    Type.show[Option[U]]
  inline def healedListOf[T](using Quotes): String =
    Type.show[List[T]]
  inline def healedEmptyOf[T](using Quotes): Expr[Option[T]] =
    '{ Option.empty[T] }
}
