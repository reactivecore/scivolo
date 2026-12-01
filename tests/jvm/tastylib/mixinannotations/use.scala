class Mixed extends Annotated

object Use {
  def names(as: Array[java.lang.annotation.Annotation]): String =
    as.map(_.annotationType.getSimpleName).mkString("[", " ", "]")

  def main(args: Array[String]): Unit = {
    val c = classOf[Mixed]
    val m = c.getMethod("m", classOf[Int], classOf[Int])
    println("m " + names(m.getAnnotations) + " " + m.getParameterAnnotations.map(names).mkString(" "))
    for n <- Seq("n", "v", "w", "f", "s") do println(n + " " + names(c.getMethod(n).getAnnotations))
    println("s_= " + names(c.getMethod("s_$eq", classOf[Int]).getAnnotations))
    for n <- Seq("v", "w", "f", "s") do println("field " + n + " " + names(c.getDeclaredField(n).getAnnotations))
  }
}
