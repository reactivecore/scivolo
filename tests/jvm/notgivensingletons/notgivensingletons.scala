import scala.util.NotGiven

trait Tag[T] { def s: String }
object Tag:
  given no: [T] => NotGiven[T <:< Singleton] => Tag[T] = new Tag[T] { def s = "non" }
  given yes: [T] => (T <:< Singleton) => Tag[T] = new Tag[T] { def s = "single" }

trait Direct[T] { def s: String }
object Direct:
  given no: [T] => NotGiven[T <:< (Singleton & Int)] => Direct[T] = new Direct[T] { def s = "other" }
  given yes: [T] => (T <:< (Singleton & Int)) => Direct[T] = new Direct[T] { def s = "single int" }

object NotGivenSingletons:
  val x: Int = 3
  object O
  def widened[T](t: T)(using tag: Tag[T]): String = tag.s
  def kept[T <: Singleton](t: T)(using tag: Tag[T]): String = tag.s
  def main(args: Array[String]): Unit =
    println((summon[Tag[Int]].s, summon[Tag[x.type]].s, summon[Tag[3]].s))
    println((summon[Tag[O.type]].s, summon[Tag[String]].s, summon[Tag[Int | String]].s))
    println((summon[Direct[Int]].s, summon[Direct[x.type]].s, summon[Direct["a"]].s))
    println((widened(3), widened(x), kept(x), kept("a")))
