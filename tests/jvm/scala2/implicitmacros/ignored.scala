//> using options -Xignore-scala2-macros
import implicitmacros.*

object Ignored {
  def main(args: Array[String]): Unit = {
    try println(Calls.one)
    catch case e: MatchError => println(e.getMessage)
    try println(Calls.one.toString)
    catch case e: MatchError => println(e.getMessage)
    try println(Calls.pick("s"))
    catch case e: MatchError => println(e.getMessage)
  }
}
