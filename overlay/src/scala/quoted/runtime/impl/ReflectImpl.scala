// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); changed:
//   compiler/src/scala/quoted/runtime/impl/QuotesImpl.scala
package scala.quoted.runtime.impl

import scala.quoted.Expr
import scala.quoted.runtime.StopMacroExpansion
import scala.reflect.TypeTest

/** The `reflect` of `QuotesImpl`. */
trait ReflectSupport { this: QuotesImpl =>

/** The subset of `quotes.reflect` the frontend implements: terms are `ExprImpl`s, types
 *  `TypeImpl`s, symbols `SymbolImpl`s, constants `ConstantImpl`s. The VM allocates it and the
 *  `...MethodsImpl` classes without running a constructor; a member not implemented here is no
 *  method of the class, which refuses the expansion.
 */
abstract class ReflectImpl
    extends reflectModule, ReflectTrees, ReflectTerms, ReflectTypes, ReflectTypeShapes, ReflectConstants, ReflectSymbols, ReflectFlags,
      ReflectDefinitions, ReflectPositions, ReflectControl, ReflectTypeTrees, ReflectStatements,
      ReflectPatterns, ReflectTypeKinds, ReflectLambdaTypes, ReflectTypeBounds {
  self: reflect.type =>

  /** `1 + s` if these `Quotes` are symbol `s`'s `asQuotes` or fill holes of quotes of it, `0`
   *  otherwise.
   */
  var searchOwner: Int = 0

  /** The quotes and holes these `Quotes` fill, in pairs, outermost first; `null` for none. */
  var searchHoles: Array[Int] = null

  /** Whether these `Quotes` may fill holes not in `searchHoles`. */
  var searchHolesUnknown: Boolean = false

  /** The splice scope of these `Quotes` (`QuoteHost.scope` when they were made). */
  var scope: Int = 0

  def reflectScope: Int = scope

  def ownerScope: Seq[Int] = (searchOwner - 1) +: (if (searchHoles == null) Seq.empty[Int] else searchHoles.toSeq)

  extension (expr: Expr[Any]) def asTerm: Term = ReflectOps.term(QuoteHost.exprId(expr)).asInstanceOf[Term]

  /** `TreeCode`, `TreeShortCode`, `TreeAnsiCode`, `TreeStructure`, `TypeReprCode`, `TypeReprShortCode`, `TypeReprAnsiCode`,
   *  `TypeReprStructure`; the rest are `Unsupported`.
   */
  object Printer extends PrinterModule {
    def TreeCode: Printer[Tree] = printer("showTree")
    def TreeShortCode: Printer[Tree] = printer("showTreeShort")
    def TreeAnsiCode: Printer[Tree] = printer("showTreeAnsi")
    def TreeStructure: Printer[Tree] = printer("showStructure")
    def TypeReprCode: Printer[TypeRepr] = printer("showType")
    def TypeReprShortCode: Printer[TypeRepr] = printer("showTypeShort")
    def TypeReprAnsiCode: Printer[TypeRepr] = printer("showTypeAnsi")
    def TypeReprStructure: Printer[TypeRepr] = printer("showTypeStructure")
    def ConstantCode: Printer[Constant] = refusing("Printer.ConstantCode")
    def ConstantStructure: Printer[Constant] = refusing("Printer.ConstantStructure")

    private def printer[T](op: String): Printer[T] = new Printer[T] {
      def show(x: T): String = ReflectOps.text(op, ReflectOps.id(x))
    }

    private def refusing[T](what: String): Printer[T] = new Printer[T] {
      def show(x: T): String = throw new Unsupported(what)
    }
  }

  /** Errors and warnings are recorded on the frontend, which reports them for the expansion;
   *  infos are `Unsupported`.
   */
  object report extends reportModule {
    def error(msg: String): Unit = ReflectOps.run("error", Array(-1), msg)
    def error(msg: String, expr: Expr[Any]): Unit = ReflectOps.run("error", Array(QuoteHost.exprId(expr)), msg)
    def error(msg: String, pos: Position): Unit = {
      val p = pos.asInstanceOf[PositionImpl]
      ReflectOps.run("errorAt", Array(p.file, p.start, p.end, p.point), msg)
    }
    def errorAndAbort(msg: String): Nothing = { error(msg); throw new StopMacroExpansion }
    def errorAndAbort(msg: String, expr: Expr[Any]): Nothing = { error(msg, expr); throw new StopMacroExpansion }
    def errorAndAbort(msg: String, pos: Position): Nothing = { error(msg, pos); throw new StopMacroExpansion }
    def throwError(msg: String): Nothing = errorAndAbort(msg)
    def throwError(msg: String, expr: Expr[Any]): Nothing = errorAndAbort(msg, expr)
    def throwError(msg: String, pos: Position): Nothing = errorAndAbort(msg, pos)
    def warning(msg: String): Unit = ReflectOps.run("warning", Array(-1), msg)
    def warning(msg: String, expr: Expr[Any]): Unit = ReflectOps.run("warning", Array(QuoteHost.exprId(expr)), msg)
    def warning(msg: String, pos: Position): Unit = {
      val p = pos.asInstanceOf[PositionImpl]
      ReflectOps.run("warningAt", Array(p.file, p.start, p.end, p.point), msg)
    }
    def info(msg: String): Unit = throw new Unsupported("report.info")
    def info(msg: String, expr: Expr[Any]): Unit = throw new Unsupported("report.info")
    def info(msg: String, pos: Position): Unit = throw new Unsupported("report.info")
  }

  object CompilationInfo extends CompilationInfoModule {
    def isWhileTyping: Boolean = ReflectOps.one("isWhileTyping") != 0
    def XmacroSettings: List[String] = {
      val settings = ReflectOps.text("macroSettings", -1)
      if (settings.isEmpty) Nil else settings.split('\n').toList
    }
  }

  /** Searches the typer answers between runs of the expansion; a failure is one without a
   *  matching candidate or one with several, none ranking above the others.
   */
  object Implicits extends ImplicitsModule {
    def search(tpe: TypeRepr): ImplicitSearchResult = searchIgnoring(tpe)()
    def searchIgnoring(tpe: TypeRepr)(ignored: Symbol*): ImplicitSearchResult = {
      val holes = if (searchHoles == null) Seq.empty[Int] else searchHoles.toSeq
      val n = if (searchHolesUnknown) -1 else holes.length / 2
      val scope = if (searchHolesUnknown) Seq.empty[Int] else holes
      found(ReflectOps.results("search", ((ReflectOps.id(tpe) +: (searchOwner - 1) +: n +: scope) ++ ignored.map(ReflectOps.id))*))
    }
    private def found(results: List[Int]): ImplicitSearchResult = results match {
      case List(1, tree)   => new SearchImpl(tree, -1).asInstanceOf[ImplicitSearchResult]
      case List(2, answer) => new SearchImpl(-2, answer).asInstanceOf[ImplicitSearchResult]
      case List(_, answer) => new SearchImpl(-1, answer).asInstanceOf[ImplicitSearchResult]
    }
  }

  given ImplicitSearchSuccessTypeTest: TypeTest[ImplicitSearchResult, ImplicitSearchSuccess] = searched(0, Int.MaxValue)
  given ImplicitSearchFailureTypeTest: TypeTest[ImplicitSearchResult, ImplicitSearchFailure] = searched(-2, -1)
  given NoMatchingImplicitsTypeTest: TypeTest[ImplicitSearchResult, NoMatchingImplicits] = searched(-1, -1)
  given AmbiguousImplicitsTypeTest: TypeTest[ImplicitSearchResult, AmbiguousImplicits] = searched(-2, -2)
  given ImplicitSearchSuccessMethods: ImplicitSearchSuccessMethods =
    QuoteHost.allocate("scala.quoted.runtime.impl.ReflectSupport$ReflectImpl$SuccessMethods").asInstanceOf[ImplicitSearchSuccessMethods]
  given ImplicitSearchFailureMethods: ImplicitSearchFailureMethods =
    QuoteHost.allocate("scala.quoted.runtime.impl.ReflectSupport$ReflectImpl$FailureMethods").asInstanceOf[ImplicitSearchFailureMethods]

  abstract class SuccessMethods extends ImplicitSearchSuccessMethods {
    extension (self: ImplicitSearchSuccess) def tree: Term =
      ReflectOps.term(self.asInstanceOf[SearchImpl].tree).asInstanceOf[Term]
  }

  abstract class FailureMethods extends ImplicitSearchFailureMethods {
    extension (self: ImplicitSearchFailure) def explanation: String =
      ReflectOps.text("searchExplanation", self.asInstanceOf[SearchImpl].answer)
  }

  private def searched[T](low: Int, high: Int): T = new SearchTest(low, high).asInstanceOf[T]
}
}

/** The result of an implicit search: the expression found, `-1` for none, `-2` for several; the
 *  number of the typer's answer if the search failed.
 */
final class SearchImpl(val tree: Int, val answer: Int)

/** The type test of the searches whose result is from `low` to `high`. */
final class SearchTest(low: Int, high: Int) extends TypeTest[Any, Any] {
  def unapply(x: Any): Option[x.type & Any] = {
    val tree = x.asInstanceOf[SearchImpl].tree
    if (tree >= low && tree <= high) Some(x) else None
  }
}
