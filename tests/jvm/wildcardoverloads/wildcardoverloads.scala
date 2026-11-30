object wildcardoverloads:
  def bar5[T](a: Class[? <: T]): Int = 1
  def bar5[T](a: Class[T], ints: Int*): Int = 2

  def main(args: Array[String]): Unit =
    println(bar5(classOf[Object]: Class[? <: Object]))
