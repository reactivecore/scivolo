package qt

import scala.quoted.*

class Box[T](val v: T)
class Tag
class Only
object Help:
  def one: Int = 1

object Q:
  inline def make: Box[Tag] = ${ makeImpl }
  def makeImpl(using Quotes): Expr[Box[Tag]] = '{ new Box[Tag](new Tag) }
  def typed[T: Type](x: Expr[T])(using Quotes): Expr[List[T]] = '{ List[T]($x) }
  def onlyArg(using Quotes) = '{ null.asInstanceOf[Only] }
  def nested(using Quotes): Expr[Int] = '{ ${ '{ Help.one } } + 1 }
  def matchIt(e: Expr[Any])(using Quotes): Int = e match
    case '{ $x: Int } => 1
    case '{ Help.one } => 2
    case '{ ($b: Box[Tag]).v } => 3
    case _ => 0
  inline def plain(using Quotes): Expr[Int] = '{ Help.one }
  def usePlain(using Quotes): Expr[Int] = plain
