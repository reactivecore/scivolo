package retain

import scala.quoted.*
import scala.quoted.runtime.impl.QuotesImpl

/** Macros asking dotty's compiler context, as enumeratum's `ValueEnumMacros` does. */
object RetainTrees:
  inline def isSet: Boolean = ${ isSetImpl }
  def isSetImpl(using q: Quotes): Expr[Boolean] =
    val ctx = q match
      case quotesImpl: QuotesImpl => quotesImpl.ctx
      case other                  => q.reflect.report.errorAndAbort(s"[$other] was not the expected class")
    Expr(ctx.settings.YretainTrees.valueIn(ctx.settingsState))

/** A macro asking it for another option. */
object OtherOption:
  inline def isSet: Boolean = ${ isSetImpl }
  def isSetImpl(using q: Quotes): Expr[Boolean] =
    val ctx = q.asInstanceOf[QuotesImpl].ctx
    Expr(ctx.settings.YcheckMods.valueIn(ctx.settingsState))
