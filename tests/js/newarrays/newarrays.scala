object newarrays:
  def nothings: Array[Nothing] = new Array[Nothing](0)
  def nulls(n: Int): Array[Null] = new Array[Null](n)

  def main(args: Array[String]): Unit =
    println(new Array[Nothing](3).getClass.getName)
    println(new Array[String](3).getClass.getName)
    println(new Array[Nothing](3).length)
    println(nothings.length + nulls(2).length)
    val o: Any = new Array[Int](3)
    val p: AnyRef = new Array[Int](3)
    println(new Array[Int](3) == o)
    println(p.eq(o.asInstanceOf[AnyRef]))
    println(new Array[Int](3).toString.isEmpty)
    val ints: Array[Int] = new Array[Int](2)
    ints(1) = 5
    println(ints.toList)
    println(Array("a").getClass.getName)
