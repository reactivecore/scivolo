import scala.quoted.*

object Twice:
  /// The results of `x`, evaluated twice, as ScalaTest's `assert` uses the left side of `===`.
  inline def twice[T](inline x: T): List[T] = ${ twiceImpl('x) }

  def twiceImpl[T: Type](x: Expr[T])(using Quotes): Expr[List[T]] =
    import quotes.reflect.*
    ValDef.let(Symbol.spliceOwner, x.asTerm) { first =>
      ValDef.let(Symbol.spliceOwner, x.asTerm) { second =>
        '{ List(${ first.asExprOf[T] }, ${ second.asExprOf[T] }) }.asTerm
      }
    }.asExprOf[List[T]]

/// A macro with a class in a splice inside its quote, which defines a class in its statements.
abstract class Names:
  var names = List.empty[String]

object Nested:
  inline def show: String = ${ showImpl }

  def showImpl(using Quotes): Expr[String] = '{
    "names: " + ${
      val all = new Names {
        val one = "one"
        locally { class Inner { def two = s"$one, two" }; names = new Inner().two :: names }
      }
      Expr(all.names.mkString)
    }
  }
