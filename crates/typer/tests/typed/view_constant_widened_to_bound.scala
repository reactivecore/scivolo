import scala.language.implicitConversions

implicit def autoOption[T](value: T): Option[T] = Some(value)

case class Item(quantity: Option[Double] = None)

def item = Item(quantity = 10)

val quantity: Option[Double] = 10
