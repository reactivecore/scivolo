//> using options -experimental
import scala.language.experimental.saferExceptions

class Inheriting extends Accessing:
  override def matched(x: Int): Picked[Int] = super.matched(x) + 1

object Exported:
  val checked = new Checked
  export checked.{f, g as renamed}

object Use:
  def main(args: Array[String]): Unit =
    given Int = 3
    println((new Inheriting().matched(2), (new Inheriting: Forms).matched(2)))

    try println((Exported.f(4), Exported.renamed("a"), Exported.f(-1)))
    catch case _: Failed => println("failed")
    try println((Exported.f(4), Exported.renamed("a")))
    catch case _: Failed => println("not thrown")

    val shown = Set("unit", "dependent", "Accessing$$super$unit")
    val methods = classOf[Accessing].getDeclaredMethods ++ classOf[Forms].getDeclaredMethods
    methods.filter(m => shown(m.getName)).map(_.toGenericString).sorted.foreach(println)
