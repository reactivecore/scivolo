package legacy

import scala.quoted.*

object Probe:
  inline def probe: Int = ${ probeImpl }
  def probeImpl(using Quotes): Expr[Int] = Expr(Stubbed.x)

object Stubbed:
  val x: Int = Sized.size

object Sized:
  def size: Int =
    val h: java.lang.invoke.MethodHandle = null
    if h == null then 1 else (h.invokeExact(): Int)
