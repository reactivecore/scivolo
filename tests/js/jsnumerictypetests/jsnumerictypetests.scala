object Jsnumerictypetests {
  def main(args: Array[String]): Unit = {
    val l: Long = 5L
    val i: Int = 5
    val d: Double = 5.0
    val b: Byte = 5
    println(l.isInstanceOf[Long])
    println(l.isInstanceOf[Int])
    println(l.isInstanceOf[Double])
    println(i.isInstanceOf[Long])
    println(i.isInstanceOf[Byte])
    println(i.isInstanceOf[Double])
    println(d.isInstanceOf[Int])
    println(b.isInstanceOf[Short])
    println((d + 0.5).isInstanceOf[Int])
  }
}
