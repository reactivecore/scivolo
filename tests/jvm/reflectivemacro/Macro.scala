import scala.quoted.*
import scala.util.Try

class Target {
  def twice(i: Int): Int = i * 2
  def wide(l: Long, d: Double): String = s"$l $d"
  def name(s: String): String = s + "!"
  def nothing(): Unit = ()
  def fail(): Int = throw new IllegalStateException("boom")
  final def fixed(): Int = 1
}

trait Greeting { def hello(): String = "hi"; def name(): String }

class Util
object Util {
  def ping: String = "pong"
}

object Reflective {
  inline def report: String = ${ reportMacro }

  private def outcome(body: => Any): String =
    Try(body).fold(e => s"${e.getClass.getName}${Option(e.getCause).fold("")(c => " " + c.getClass.getName)}", String.valueOf)

  def reportMacro(using q: Quotes): Expr[String] = {
    val info = q.reflect.CompilationInfo
    val settings = Try(info.getClass.getMethod("XmacroSettings").invoke(info).asInstanceOf[List[String]]).getOrElse(Nil)
    val c = classOf[Target]
    val t = new Target
    val twice = c.getMethod("twice", classOf[Int])
    val lines = List(
      s"settings $settings",
      s"name ${twice.getName} ${twice.getParameterTypes.length}",
      outcome(twice.invoke(t, Integer.valueOf(21))),
      outcome(twice.invoke(t, java.lang.Short.valueOf(4.toShort))),
      outcome(twice.invoke(t, java.lang.Long.valueOf(4L))),
      outcome(twice.invoke(t)),
      outcome(twice.invoke(null, Integer.valueOf(1))),
      outcome(twice.invoke("other", Integer.valueOf(1))),
      outcome(c.getMethod("wide", classOf[Long], classOf[Double]).invoke(t, Integer.valueOf(1), java.lang.Float.valueOf(2f))),
      outcome(c.getMethod("name", classOf[String]).invoke(t, "a")),
      outcome(c.getMethod("name", classOf[String]).invoke(t, Integer.valueOf(1))),
      outcome(c.getMethod("nothing").invoke(t)),
      outcome(c.getMethod("fail").invoke(t)),
      outcome(c.getMethod("hashCode").invoke("a")),
      outcome(classOf[Util].getMethod("ping").invoke(null)),
      outcome(c.getMethod("missing")),
      Try(c.getMethod("twice", classOf[String])).failed.map(_.getMessage).getOrElse("found"),
      Try(c.getMethod("twice", classOf[java.lang.Integer])).failed.map(_.getMessage).getOrElse("found"),
      s"executable ${twice.isInstanceOf[java.lang.reflect.Executable]}",
      twice.toString,
      c.getMethod("fixed").toString,
      classOf[Greeting].getMethod("hello").toString,
      classOf[Greeting].getMethod("name").toString,
      classOf[Util].getMethod("ping").toString,
      outcome(c.getMethod("clone")),
      outcome(classOf[Array[Int]].getMethod("clone"))
    )
    Expr(lines.mkString("\n"))
  }
}
