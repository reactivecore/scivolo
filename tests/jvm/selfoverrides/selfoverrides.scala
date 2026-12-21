import scala.reflect.ClassTag

trait Like[+A] extends scala.collection.immutable.IndexedSeq[A] { self: Chunk[A] =>
  def copied[A1 >: A](implicit tag: ClassTag[A1]): Array[A1] = self.toArray
}

abstract class Chunk[+A] extends Like[A] {
  override def toArray[A1 >: A: ClassTag]: Array[A1] = {
    val dest = Array.ofDim[A1](length)
    for (i <- 0 until length) dest(i) = apply(i)
    dest
  }
}

@main def Test(): Unit = {
  val c = new Chunk[Int] { def length = 2; def apply(i: Int) = i }
  println(c.copied[Int].toList)
}
