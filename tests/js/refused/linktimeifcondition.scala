// refused: 6:35: Illegal expression in the condition of a linkTimeIf.
import scala.scalajs.LinkingInfo

object Main {
  def main(args: Array[String]): Unit =
    println(LinkingInfo.linkTimeIf(LinkingInfo.developmentMode)("dev")("prod"))
}
