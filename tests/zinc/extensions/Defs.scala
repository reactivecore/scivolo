package p

import scala.language.implicitConversions

class Box(val i: Int)

extension (b: Box) def doubled: Box = Box(b.i * 2)

def topLevel(i: Int): Box = Box(i)

val topVal: Int = 3

trait Show[T]:
  def show(t: T): String

object Show:
  given Show[Box] = b => s"Box${b.i}"

class Converted(val i: Int)

object Conv:
  given Conversion[Int, Converted] = Converted(_)

class Ctx

object Ctxs:
  given ctx: Ctx = Ctx()
