import org.lib.util.{Buildable, Tied}

object Qualifiedprivate {
  def main(args: Array[String]): Unit = {
    println(implicitly[Buildable[Char]].name)
    println(implicitly[Tied[Char]].name)
  }
}
