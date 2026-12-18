import scala.scalanative.meta.LinktimeInfo

object linktimemode {
  def main(args: Array[String]): Unit =
    println(s"debug=${LinktimeInfo.debugMode} release=${LinktimeInfo.releaseMode}")
}
