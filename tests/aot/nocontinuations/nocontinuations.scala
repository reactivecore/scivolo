import scala.scalanative.meta.LinktimeInfo.isContinuationsSupported
import scala.scalanative.runtime.Continuations.{boundary, suspend}

@main def nocontinuations(): Unit =
  println(isContinuationsSupported)
  println(boundary[Int](suspend[Int, Int](k => k(41)) + 1))
