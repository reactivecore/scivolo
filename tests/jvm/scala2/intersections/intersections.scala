import intersections.*

class Overriding extends Methods[Both, Both] {
  override def plainSecond[V](v: V): V & Plain = {
    println("overridden result")
    super.plainSecond(v)
  }
  override def argumentBounded[V <: Base](v: Plain & V): String = "overridden argument"
}

object Intersections {
  def main(args: Array[String]): Unit = {
    val m = new Methods[Both, Both]
    val b = new Both
    val plain: Plain = m.plainSecond(b)
    val derived: Derived = m.boundedByBase(b)
    println(plain eq derived)
    println(m.classSecond(b) eq b)
    println(m.boundedByClass(b) eq b)
    println(m.boundedByClassFirst(b) eq b)
    println(m.boundedByTrait(b) eq b)
    println(m.boundedByDerived(b) eq b)
    println(m.boundedByParameter[Base, Both](b) eq b)
    println(m.two[Both, Both](b) eq b)
    println(m.twoOfOneBound[Both, Both, Both](b) eq b)
    println(m.higherKinded[[X] =>> Both, Int](b) eq b)
    println(m.higherKindedBounded[[X] =>> Both, Int](b) eq b)
    println(m.ofClass(b) eq b)
    println(m.ofClassBounded(b) eq b)
    println(m.argument(b))
    println(m.argumentBounded(b))
    println(Caller.plainSecond(new Overriding, b) == b)
    println(Caller.argumentBounded(new Overriding, b))
  }
}
