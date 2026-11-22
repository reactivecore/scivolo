//> using scala 3.9.0
def two(a: Int, b: Int): Array[Array[Int]] =
  Array.ofDim[Int](a,
    b)

def three: Array[Array[Array[String]]] = Array.ofDim[String](2, 3, 4)

@main def ofdims(): Unit =
  println(two(2, 3).map(_.length).toList)
  println(three(1)(2).length)
