import je.Color
import scala.deriving.Mirror

object enummirrorsummon:
  def main(args: Array[String]): Unit =
    val m = summon[Mirror.SumOf[Color]]
    println(m.ordinal(Color.GREEN))
