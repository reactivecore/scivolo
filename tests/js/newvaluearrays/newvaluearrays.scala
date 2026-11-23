class Meter(val v: Int) extends AnyVal

object newvaluearrays:
  def main(args: Array[String]): Unit =
    val ms = new Array[Meter](2)
    ms(1) = new Meter(4)
    println(ms(1).v)
    println(ms(0).asInstanceOf[AnyRef] == null)
    val us = new Array[Unit](2)
    println(us(0))
    println(us.length)
    val ss: Array[String] = new Array[String](1)
    println(ss(0))
