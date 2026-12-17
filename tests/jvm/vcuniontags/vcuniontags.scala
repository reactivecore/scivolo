import scala.reflect.ClassTag

object vcuniontags:
  final case class Lng(v: Long) extends AnyVal
  final case class Str(v: String) extends AnyVal
  final class Plain(val v: Int) extends AnyVal
  trait Mark extends Any
  final class Marked(val v: Int) extends AnyVal with Mark
  final class Marked2(val v: String) extends AnyVal with Mark

  def main(args: Array[String]): Unit =
    println(summon[ClassTag[Lng | Str]])
    println(summon[ClassTag[Lng | String]])
    println(summon[ClassTag[Lng | Int]])
    println(summon[ClassTag[Lng | Null]])
    println(summon[ClassTag[Lng | Str | String]])
    println(summon[ClassTag[Plain | Lng]])
    println(summon[ClassTag[Marked | Marked2]].runtimeClass.getSimpleName)
    println(summon[ClassTag[Lng | Lng]].runtimeClass.getSimpleName)
    println(summon[ClassTag[Option[Int] | Lng]])
    println(summon[ClassTag[Lng | Nothing]].runtimeClass.getSimpleName)
    println(summon[ClassTag[Lng | Str]].newArray(1).getClass.getSimpleName)
