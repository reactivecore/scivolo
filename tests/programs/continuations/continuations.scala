//> using scala 3.9.0

import scala.scalanative.meta.LinktimeInfo.{isContinuationsSupported, isMultiShotContinuationsSupported}
import scala.scalanative.runtime.Continuations
import scala.scalanative.runtime.Continuations.multi

/** One-shot and multi-shot continuations, each where it is supported; where it is not, the result
 *  they give and, on stderr, which kind is unsupported.
 */
@main def continuations(): Unit =
  if isContinuationsSupported then
    println(Continuations.boundary[Int](Continuations.suspend[Int, Int](k => k(41)) + 1))
  else unsupported("one-shot")
  if isMultiShotContinuationsSupported then println(multi.boundary[Int](multi.suspend[Int, Int](k => k(41)) + 1))
  else unsupported("multi-shot")

def unsupported(kind: String): Unit =
  System.err.println(s"$kind continuations unsupported")
  println(42)
