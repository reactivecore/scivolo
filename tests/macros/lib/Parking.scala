package macrolib

import scala.quoted.*

trait Showing[T]:
  def show: String

object Showing:
  def of[T](text: String): Showing[T] = new Showing[T] { def show = text }

trait Label[T]:
  def label: String

trait Loop[T]

object Loop:
  given grow[T](using Loop[List[T]]): Loop[T] = new Loop[T] {}

/** Macros that make implicit searches: many, nested, diverging, and failing after one. */
object Parking:
  inline def shows[T <: Tuple]: List[String] = ${ showsImpl[T] }

  def showsImpl[T <: Tuple: Type](using Quotes): Expr[List[String]] =
    def elems[X: Type]: List[Expr[String]] = Type.of[X] match
      case '[h *: t] =>
        val s = Expr.summon[Showing[h]].getOrElse(quotes.reflect.report.errorAndAbort("no Showing"))
        '{ $s.show } :: elems[t]
      case _ => Nil
    Expr.ofList(elems[T])

  /** The sum of 5000 arrays made before the searches of `shows[T]` and read after them. */
  inline def keptSum[T <: Tuple]: Int = ${ keptSumImpl[T] }

  def keptSumImpl[T <: Tuple: Type](using Quotes): Expr[Int] =
    val kept = List.tabulate(5000)(i => Array(i))
    showsImpl[T]
    Expr(kept.map(_(0)).sum)

  /** A `Showing[T]` of the `Label[T]` it searches, after a collection and new garbage. */
  transparent inline given labelled[T]: Showing[T] = ${ labelledImpl[T] }

  def labelledImpl[T: Type](using Quotes): Expr[Showing[T]] =
    System.gc()
    val garbage = List.fill(20000)(Array.fill(4)(-1))
    val l = Expr.summon[Label[T]].getOrElse(quotes.reflect.report.errorAndAbort("no Label"))
    val size = Expr(garbage.size.toString)
    '{ Showing.of[T]($l.label + $size) }

  inline def diverges: Boolean = ${ divergesImpl }

  def divergesImpl(using Quotes): Expr[Boolean] = Expr(Expr.summon[Loop[Int]].isDefined)

  inline def failsAfter[T]: Int = ${ failsAfterImpl[T] }

  def failsAfterImpl[T: Type](using Quotes): Expr[Int] =
    Expr.summon[T]
    throw IllegalStateException("after the search")

  /** The `Showing[Held]` it searches while it holds the monitor that search's macro enters. */
  inline def locked: String = ${ lockedImpl }

  def lockedImpl(using Quotes): Expr[String] = Held.synchronized {
    val s = Expr.summon[Showing[Held]].getOrElse(quotes.reflect.report.errorAndAbort("no Showing"))
    '{ $s.show + " locked" }
  }

  /** What `Initializing.seen` holds, a search made while `Initializing` is constructed. */
  inline def initializing: String = ${ initializingImpl }

  def initializingImpl(using q: Quotes): Expr[String] =
    Peeked.quotes = q
    Expr(Initializing.seen)

class Held

object Held:
  transparent inline given Showing[Held] = ${ heldImpl }

  def heldImpl(using Quotes): Expr[Showing[Held]] = Held.synchronized('{ Showing.of[Held]("held") })

class Peeked

object Peeked:
  /** The `Quotes` of `Parking.initializing`, which `Initializing` searches with. */
  var quotes: Quotes = null

  transparent inline given Showing[Peeked] = ${ peekedImpl }

  def peekedImpl(using Quotes): Expr[Showing[Peeked]] =
    val seen = Expr(s"peeked ${Initializing.seen}")
    '{ Showing.of[Peeked]($seen) }

class Refusing

object Refusing:
  transparent inline given Showing[Refusing] = ${ refusingImpl }

  def refusingImpl(using Quotes): Expr[Showing[Refusing]] =
    val doc = Expr(quotes.reflect.Symbol.spliceOwner.docstring.getOrElse("no docstring"))
    '{ Showing.of[Refusing]($doc) }

/** A module whose construction searches a `Showing[Peeked]`, whose macro reads the module. */
object Initializing:
  val seen: String =
    given Quotes = Peeked.quotes
    Expr.summon[Showing[Peeked]].map(_.show).getOrElse("none")
