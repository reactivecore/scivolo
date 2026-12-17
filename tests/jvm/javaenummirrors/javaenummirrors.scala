import java.time.DayOfWeek
import scala.compiletime.constValueTuple
import scala.deriving.Mirror

object javaenummirrors:
  def name(d: DayOfWeek): String = d match
    case DayOfWeek.MONDAY => "mon"
    case _ => "other"

  def main(args: Array[String]): Unit =
    println(compiletime.testing.typeChecks("summon[Mirror.SumOf[java.time.Month]]"))
    println(name(DayOfWeek.FRIDAY))
    val m = summon[Mirror.SumOf[DayOfWeek]]
    println(constValueTuple[m.MirroredElemLabels])
    println(m.ordinal(DayOfWeek.TUESDAY))
    println(m.ordinal(DayOfWeek.SUNDAY))
