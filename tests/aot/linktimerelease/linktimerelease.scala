//> using nativeMode "release-fast"
import scala.scalanative.meta.LinktimeInfo

object linktimerelease {
  def main(args: Array[String]): Unit =
    println(s"debug=${LinktimeInfo.debugMode} release=${LinktimeInfo.releaseMode}")
}
