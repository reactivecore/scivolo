//> using scala 3.9.0

import scala.scalanative.meta.LinktimeInfo.{isContinuationsSupported, isMultiShotContinuationsSupported}
import scala.scalanative.runtime.Continuations.multi.{boundary, suspend}

/** The one-shot and multi-shot continuations are both supported or both not. */
@main def continuations(): Unit =
  println(isContinuationsSupported == isMultiShotContinuationsSupported)
  if isMultiShotContinuationsSupported then println(boundary[Int](suspend[Int, Int](k => k(41)) + 1))
  else println(42)
