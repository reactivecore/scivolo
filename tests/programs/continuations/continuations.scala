//> using scala 3.9.0

import scala.scalanative.meta.LinktimeInfo.{isContinuationsSupported, isMultiShotContinuationsSupported}
import scala.scalanative.runtime.Continuations
import scala.scalanative.runtime.Continuations.multi

/** One-shot and multi-shot continuations, each where it is supported. */
@main def continuations(): Unit =
  if isContinuationsSupported then
    println(Continuations.boundary[Int](Continuations.suspend[Int, Int](k => k(41)) + 1))
  else println(42)
  if isMultiShotContinuationsSupported then println(multi.boundary[Int](multi.suspend[Int, Int](k => k(41)) + 1))
  else println(42)
