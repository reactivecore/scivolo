import scala.quoted.*

object Inlines {
  inline def inc(inline x: Int): Int = x + 1
  inline def twice(x: Int): Int = x + x
}

object Rebuild {
  /** `v` with each inlined call in it built again and its innermost code multiplied by 10. */
  inline def tenfold(inline v: Int): Int = ${ tenfoldImpl('v) }

  def tenfoldImpl(v: Expr[Int])(using Quotes): Expr[Int] = {
    import quotes.reflect.*
    def rebuilt(t: Term): Term = t match {
      case Inlined(call, bindings, body) => Inlined(call, bindings, rebuilt(body))
      case t                             => '{ ${ t.asExprOf[Int] } * 10 }.asTerm
    }
    rebuilt(v.asTerm).asExprOf[Int]
  }

  /** As `tenfold`, by `Inlined.copy`. */
  inline def copied(inline v: Int): Int = ${ copiedImpl('v) }

  def copiedImpl(v: Expr[Int])(using Quotes): Expr[Int] = {
    import quotes.reflect.*
    def rebuilt(t: Term): Term = t match {
      case Inlined(call, bindings, body) => Inlined.copy(t)(call, bindings, rebuilt(body))
      case t                             => '{ ${ t.asExprOf[Int] } * 10 }.asTerm
    }
    rebuilt(v.asTerm).asExprOf[Int]
  }

  /** `v` in an `Inlined` of value `x` and without a call, copied with one more binding and with a call. */
  inline def bound(inline v: Int): Int = ${ boundImpl('v) }

  def boundImpl(v: Expr[Int])(using Quotes): Expr[Int] = {
    import quotes.reflect.*
    val x = Symbol.newVal(Symbol.spliceOwner, "x", TypeRepr.of[Int], Flags.EmptyFlags, Symbol.noSymbol)
    val y = Symbol.newVal(Symbol.spliceOwner, "y", TypeRepr.of[Int], Flags.EmptyFlags, Symbol.noSymbol)
    val xDef = ValDef(x, Some(v.asTerm))
    val yDef = ValDef(y, Some('{ ${ Ref(x).asExprOf[Int] } * 100 }.asTerm))
    val single = Inlined(None, List(xDef), Ref(x))
    val sum = '{ ${ Ref(x).asExprOf[Int] } + ${ Ref(y).asExprOf[Int] } }.asTerm
    Inlined.copy(single)(Some(v.asTerm), List(xDef, yDef), sum).asExprOf[Int]
  }

  /** An inline call the macro makes in an `Inlined` without a call. */
  inline def outer(inline v: Int): Int = ${ outerImpl('v) }

  def outerImpl(v: Expr[Int])(using Quotes): Expr[Int] = {
    import quotes.reflect.*
    Inlined(None, Nil, '{ Inlines.inc($v) * 3 }.asTerm).asExprOf[Int]
  }

  /** What a macro sees of `v` and of `v` built again: calls, bindings, types and positions. */
  inline def seen(inline v: Any): String = ${ seenImpl('v) }

  def seenImpl(v: Expr[Any])(using Quotes): Expr[String] = {
    import quotes.reflect.*
    def at(p: Position) = s"${p.startLine}:${p.startColumn}-${p.endLine}:${p.endColumn}"
    def parts(name: String, t: Tree): String = t match {
      case t @ Inlined(call, bindings, body) =>
        val calls = call.map(c => c.show.drop(c.show.indexOf("Local")) + " at " + at(c.pos))
        val names = bindings.map(_.name.takeWhile(_ != '$'))
        s"$name: call $calls, $names, type ${t.tpe.show}, body ${body.tpe.show} at ${at(body.pos)}, at ${at(t.pos)}"
      case t => s"$name: ${t.show}"
    }
    val t = v.asTerm match {
      case Inlined(None, Nil, inner) => inner
      case t                         => t
    }
    val lines = t match {
      case Inlined(call, bindings, body) =>
        List(
          parts("original", t),
          parts("applied", Inlined(call, bindings, body)),
          parts("outer", Inlined(None, Nil, body)),
          parts("nested", Inlined(call, Nil, Inlined(None, Nil, t.asInstanceOf[Term]))),
          parts("copied", Inlined.copy(t)(None, bindings, body)),
          parts("literal", Inlined.copy(t)(call, Nil, Literal(IntConstant(1)))),
          "same: " + (Inlined.copy(t)(call, bindings, body) == t),
        )
      case t => List(parts("other", t))
    }
    Expr(lines.mkString("\n"))
  }
}
