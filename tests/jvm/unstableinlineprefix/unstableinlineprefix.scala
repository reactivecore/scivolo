object Contexts:
  class Context { val box: Box = Box("ctx") }
  inline def ctx(using ctx: Context): Context = ctx

final class Box(val s: String):
  inline def use[R](action: String => R): R = action(s)

import Contexts.*

class P:
  def run()(using Context): Int = ctx.box.use(_.length)

object Test:
  def main(args: Array[String]): Unit =
    println(P().run()(using Context()))
