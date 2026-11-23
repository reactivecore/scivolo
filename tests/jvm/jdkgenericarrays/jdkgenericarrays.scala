class Coll[E] extends java.util.AbstractCollection[E]:
  def iterator(): java.util.Iterator[E] = java.util.Collections.emptyIterator[E]()
  def size(): Int = 0
  override def toArray[T <: Object](a: Array[T]): Array[T] = a

object jdkgenericarrays:
  def main(args: Array[String]): Unit =
    val c: java.util.Collection[Int] = new Coll[Int]
    println(c.toArray(Array[String]("x", "y")).length)
