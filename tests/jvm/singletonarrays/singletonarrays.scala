import scala.reflect.ClassTag

object singletonarrays:
  type M[X] <: String = X match
    case Int => "a"
    case Long => "b"

  def mk[T: ClassTag](x: T): Array[x.type] = Array[T](x).asInstanceOf[Array[x.type]]
  def first[T](x: T, a: Array[x.type]): T = a(0)
  def wild[X](a: Array[? <: M[X]]): Int = a.length
  def bounded[X, T <: M[X]](a: Array[T]): Int = a.length

  def main(args: Array[String]): Unit =
    val five = 5
    println(mk(five).length)
    println(first(five, mk(five)))
    println(wild[Int](Array("a")))
    for name <- List("bounded", "first", "mk", "wild") do
      val m = getClass.getDeclaredMethods.find(_.getName == name).get
      println(m.getParameterTypes.map(_.getSimpleName).mkString(name + "(", ", ", "): ") + m.getReturnType.getSimpleName)
