sealed trait SelectResult[+T]
case class DefaultResult[T](value: T) extends SelectResult[T]

class Source[T]:
  case class Received(value: T) extends SelectResult[T]

class Sink[T]:
  case class Sent() extends SelectResult[Unit]

def value[T](r: SelectResult[T], timeout: T): T | Unit =
  r match
    case r: Source[T]#Received => r.value
    case _: Sink[?]#Sent       => ()
    case _: DefaultResult[?]   => timeout

def named[T](r: SelectResult[T]): Any =
  r match
    case r: Source[t]#Received => r.value
    case _                     => ()
