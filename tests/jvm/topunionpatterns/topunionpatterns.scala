sealed trait SelectResult[+T]
case class DefaultResult[T](value: T) extends SelectResult[T]

class Source[T]:
  case class Received(value: T) extends SelectResult[T]

class Sink[T]:
  case class Sent() extends SelectResult[Unit]

sealed trait ChannelClosed
case object Done extends ChannelClosed

def value[TV, T](r: TV | SelectResult[T] | ChannelClosed, timeoutValue: TV): TV | T | ChannelClosed =
  r match
    case r: Source[T]#Received => r.value
    case c: ChannelClosed      => c
    case _: Sink[?]#Sent       => throw new IllegalStateException()
    case _: DefaultResult[?]   => Done
    case _: TV @unchecked      => timeoutValue

def described[TV, T](r: TV | SelectResult[T]): String =
  r match
    case d: DefaultResult[u] => "default " + (d.value: Any)
    case _                   => "other"

object topunionpatterns:
  def main(args: Array[String]): Unit =
    val s = Source[Int]()
    println(value[String, Int](s.Received(1), "timeout"))
    println(value[String, Int](Done, "timeout"))
    println(value[String, Int](DefaultResult(2), "timeout"))
    println(value[String, Int]("x", "timeout"))
    println(described[String, Int](DefaultResult(3)))
    println(described[String, Int]("y"))
