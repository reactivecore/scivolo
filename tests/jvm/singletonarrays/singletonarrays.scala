import scala.reflect.ClassTag

class Meters(val n: Int) extends AnyVal

trait Base[T]:
  def len(x: T, a: Array[x.type]): Int
  def same(x: T, a: Array[x.type]): Array[x.type]
class Ints extends Base[Int]:
  def len(x: Int, a: Array[x.type]): Int = a.length
  def same(x: Int, a: Array[x.type]): Array[x.type] = a
class Refs[U <: AnyRef] extends Base[U]:
  def len(x: U, a: Array[x.type]): Int = a.length + 1
  def same(x: U, a: Array[x.type]): Array[x.type] = a

object singletonarrays:
  type M[X] <: String = X match
    case Int => "a"
    case Long => "b"

  def mk[T: ClassTag](x: T): Array[x.type] = Array[T](x).asInstanceOf[Array[x.type]]
  def first[T](x: T, a: Array[x.type]): T = a(0)
  def wild[X](a: Array[? <: M[X]]): Int = a.length
  def bounded[X, T <: M[X]](a: Array[T]): Int = a.length
  def boxed(x: Meters): Array[x.type] = Array[Meters](x).asInstanceOf[Array[x.type]]
  def use[T](b: Base[T], x: T, a: Array[T]): Int =
    val xs = a.asInstanceOf[Array[x.type]]
    b.len(x, b.same(x, xs))

  def main(args: Array[String]): Unit =
    val five = 5
    println(mk(five).length)
    println(first(five, mk(five)))
    println(wild[Int](Array("a")))
    println(boxed(Meters(4))(0).n)
    println(use(Ints(), 3, Array(1, 2)))
    println(use(Refs[String](), "a", Array("b")))
    for name <- List("bounded", "boxed", "first", "mk", "wild") do
      val m = getClass.getDeclaredMethods.find(_.getName == name).get
      println(m.getParameterTypes.map(_.getSimpleName).mkString(name + "(", ", ", "): ") + m.getReturnType.getSimpleName)
