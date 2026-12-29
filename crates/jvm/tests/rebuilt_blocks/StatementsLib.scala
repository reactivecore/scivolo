import scala.quoted.*

/** Macros that put the value of the first definition of their argument into statements and parents of classes. */
object Mac {
  private def first(using Quotes)(v: Expr[Any]): Expr[Int] = {
    import quotes.reflect.*
    def go(t: Term): Term = t match {
      case Inlined(_, _, e) => go(e)
      case Block(ValDef(_, _, Some(rhs)) :: _, _) => rhs
      case t => t
    }
    go(v.asTerm).asExprOf[Int]
  }
  inline def ofClass(inline v: Any): Int = ${ ofClassI('v) }
  def ofClassI(v: Expr[Any])(using Quotes): Expr[Int] =
    '{ class C { var k = 0; k += ${ first(v) }; { k += ${ first(v) } } }; (new C).k }
  inline def ofObject(inline v: Any): Int = ${ ofObjectI('v) }
  def ofObjectI(v: Expr[Any])(using Quotes): Expr[Int] = '{ object O { var k = 0; k += ${ first(v) }; def m = k }; O.m + O.k }
  inline def ofAnonymous(inline v: Any): Int = ${ ofAnonymousI('v) }
  def ofAnonymousI(v: Expr[Any])(using Quotes): Expr[Int] =
    '{ trait T { def m: Int }; val t = new T { print(${ first(v) }); lazy val z = ${ first(v) }; def m = z + z }; t.m }
  inline def ofParent(inline v: Any): Int = ${ ofParentI('v) }
  def ofParentI(v: Expr[Any])(using Quotes): Expr[Int] =
    '{ class B(val i: Int); class C extends B(${ first(v) }); (new C).i }
}
