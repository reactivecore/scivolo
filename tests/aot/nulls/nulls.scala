import scala.annotation.static
import scala.scalanative.annotation.nooptimize
import scala.scalanative.libc.stdlib.getenv
import scala.scalanative.unsafe.*

/** Null where the type of a value suggests an object: boxed null pointers and static parameters. */
class Base(val x: Int)
class Derived(y: Int) extends Base(y)
object Base {
  @static @noinline def cast(a: Base): Derived = a.asInstanceOf[Derived]
  @static @noinline def read(a: Base): Int = a.x
  @static @noinline private def hidden(a: Base): Int = a.x
  def readHidden(a: Base): Int = hidden(a)
}

trait Named { def name: String }
class Calls { final def fixed: Int = 1; def virt: Int = 2 }

object nulls {
  def name(f: => Any): String = try String.valueOf(f) catch { case e: Throwable => e.getClass.getSimpleName }

  def cast(): Any = (getenv(c"SCIVOLO_UNSET"): Any).asInstanceOf[String]
  def twice(): Any = getenv(c"SCIVOLO_UNSET").asInstanceOf[Object].asInstanceOf[Runnable]
  @nooptimize def unoptimized(): Any = (getenv(c"SCIVOLO_UNSET"): Any).asInstanceOf[String]

  def main(args: Array[String]): Unit = {
    println(List(name(cast()), name(twice()), name(unoptimized())))
    println(List(name(Base.cast(new Derived(4)).x), name(Base.cast(null)), name(Base.cast(new Base(1)))))
    println(List(name(Base.read(new Base(2))), name(Base.read(null)), name(Base.readHidden(null))))

    val calls: Calls = if (args.length > 99) new Calls else null
    val named: Named = if (args.length > 99) new Named { def name = "n" } else null
    println(List(name(throw null), name(calls.fixed), name(calls.virt), name(named.name)))
  }
}
