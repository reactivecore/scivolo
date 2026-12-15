import scala.compiletime.*

class Kind[T](val name: String)
trait Low { given low[T]: Kind[T] = Kind("fallback") }
object Kind extends Low {
  transparent inline given high[T]: Kind[T] = inline erasedValue[T] match {
    case _: IArray[t] => Kind[T]("iarray")
  }
}

class Named[T](val name: String)
trait LowNamed { given low[T]: Named[T] = Named("fallback") }
object Named extends LowNamed {
  transparent inline given high[T]: Named[T] = inline erasedValue[T] match {
    case _: NamedTuple.NamedTuple[ns, vs] => Named[T]("named")
  }
}

object Test {
  def main(args: Array[String]): Unit = {
    println(summon[Kind[IArray[Int]]].name)
    println(summon[Named[(a: Int, b: String)]].name)
  }
}
