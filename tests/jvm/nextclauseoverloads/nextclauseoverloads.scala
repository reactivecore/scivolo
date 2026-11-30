def abandon[T](op: => T): T = abandon(op)(())

def abandon[T](op: => T)(onAbandon: => Unit): T = op

def bounded[T <: AnyVal](op: T): T = bounded(op)("b")

def bounded[T <: AnyVal](op: T)(s: String): T = op

object nextclauseoverloads:
  def main(args: Array[String]): Unit =
    println(abandon(42))
    println(bounded(7))
