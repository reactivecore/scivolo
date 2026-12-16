// Java annotation arguments that refer to constants, as in Pekko's flight recorder events.
import jdk.jfr.{Category, Event, Label, Name, Timespan}

object Names:
  final val Sent = "Sent"
  final val Full = "pekko.Sent"
  inline val Remote = "Remote"

@Name(Names.Full)
@Label(Names.Sent)
@Category(Array("Pekko", Names.Remote))
final class Sent(@Timespan(Timespan.NANOSECONDS) val nanos: Long) extends Event

@Deprecated(since = "a" + "b", forRemoval = 2 * 3 == 6)
final class DeprecatedEvent

object Main:
  def main(args: Array[String]): Unit =
    val c = classOf[Sent]
    println(c.getAnnotation(classOf[Name]).value)
    println(c.getAnnotation(classOf[Label]).value)
    println(c.getAnnotation(classOf[Category]).value.mkString(" "))
    c.getConstructors.head.getParameterAnnotations.head.foreach:
      case t: Timespan => println(t.value)
      case other => println(other)
    val deprecated = classOf[DeprecatedEvent].getAnnotation(classOf[Deprecated])
    println(deprecated.since)
    println(deprecated.forRemoval)
