package patterntags

import scala.quoted.*

/** Quote patterns that refer to a type of the macro, whose tag is searched beside other givens. */
object Macros {
  inline def besideAnother[T](x: T): String = ${ besideAnotherImpl[T]('x) }
  def besideAnotherImpl[T: Type](x: Expr[T])(using Quotes): Expr[String] = {
    given Type[Long] = Type.of[Long]
    '{ Option($x) } match { case '{ type u; $y: Option[`u`] } => Expr(Type.show[(u, T)]) }
  }

  inline def twoTags[T, S](x: T): String = ${ twoTagsImpl[T, S]('x) }
  def twoTagsImpl[T: Type, S: Type](x: Expr[T])(using Quotes): Expr[String] =
    x match {
      case '{ $p: (T, S) } => Expr("pair " + Type.show[(T, S)])
      case '{ $y: t } => Expr("value " + Type.show[(t, T, S)])
    }

  inline def innerTag[T, S](x: T): String = ${ innerTagImpl[T, S]('x) }
  def innerTagImpl[T: Type, S: Type](x: Expr[T])(using Quotes): Expr[String] = {
    given Type[T] = Type.of[String].asInstanceOf[Type[T]]
    Type.of[S] match {
      case '[List[T]] => Expr("list of the inner tag's " + Type.show[T])
      case '[t] => Expr("other " + Type.show[(t, T)])
    }
  }

  inline def besideClause[T, S](x: T): String = ${ besideClauseImpl[T, S]('x) }
  def besideClauseImpl[T, S](x: Expr[T])(using t: Type[T], s: Type[S], q: Quotes): Expr[String] = {
    def shown(using z: Type[List[T]]): Expr[String] =
      Type.of[S] match {
        case '[List[T]] => Expr("list of " + Type.show[T])
        case '[t] => Expr("other " + Type.show[(t, T)])
      }
    shown
  }
}
