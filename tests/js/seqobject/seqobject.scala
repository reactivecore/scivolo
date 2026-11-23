object Digits extends Seq[Int] {
  def apply(i: Int): Int = i + 1
  def length: Int = 4
  def iterator: Iterator[Int] = Iterator(1, 2, 3, 4)
}

object Seqobject {
  def main(args: Array[String]): Unit = {
    println(Digits.indexWhere(_ >= 2, 1))
    println(Digits.segmentLength(_ <= 3, 1))
    println(Digits.toList)
  }
}
