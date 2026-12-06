trait Hidden:
  private def p: String = "hidden"
  def usesHidden: String = p

class Shown:
  def p: String = "shown"

object shownforwarders extends Shown with Hidden

object paramforwarders extends scala.util.matching.Regex("a+"):
  def mirror(module: AnyRef): Class[?] =
    Class.forName(module.getClass.getName.stripSuffix("$"), true, module.getClass.getClassLoader)

  def main(args: Array[String]): Unit =
    println(mirror(this).getMethod("pattern").invoke(null))
    println(mirror(this).getMethod("regex").invoke(null))
    println(mirror(shownforwarders).getMethod("p").invoke(null))
