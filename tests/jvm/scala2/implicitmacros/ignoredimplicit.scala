//> using options -Xignore-scala2-macros
import implicitmacros.*

object IgnoredImplicit {
  def main(args: Array[String]): Unit = println(summon[Show[Int]].text)
}
