package ofdim

object Matrices:
  def longs(n: Int): Array[Array[Long]] = Array.ofDim[Long](n, 64)
  def strings(n: Int): Array[Array[Array[String]]] = Array.ofDim[String](n, 2, 3)
  def rows(n: Int): Array[Array[Int]] = Array.ofDim[Array[Int]](n)

object Test:
  def main(args: Array[String]): Unit =
    val l = Matrices.longs(3)
    val s = Matrices.strings(2)
    println(s"${l.length} ${l(0).length} ${l(2)(63)} ${s(1)(1).length} ${s(1)(1)(2)} ${Matrices.rows(4).length}")
