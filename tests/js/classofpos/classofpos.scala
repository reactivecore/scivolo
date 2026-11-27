class P
object classofpos {
  def f(): String = classOf[P].getName
  def g(): Class[?] = classOf[P]
  def h(): String = classOf[Int].getName + classOf[Array[P]].getSimpleName
  def main(args: Array[String]): Unit = println(s"${f()} ${g().getName} ${h()}")
}
