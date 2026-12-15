// A one-shot continuation, which executables support with multithreading only.
import scala.scalanative.meta.LinktimeInfo.isContinuationsSupported
import scala.scalanative.runtime.Continuations.{boundary, suspend}

@main def oneshot(): Unit =
  println(isContinuationsSupported)
  println(boundary[Int](suspend[Int, Int](k => k(41)) + 1))
