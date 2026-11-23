import language.experimental.erasedDefinitions
import language.experimental.saferExceptions

class Proof extends compiletime.Erased
class Fail extends Exception

object Erasedcontexts:
  given Proof = Proof()

  def ctx(n: Int): (erased Proof) ?=> String = s"ctx $n"
  def mixed(n: Int): (erased Proof, Int) ?=> List[String] = List(s"mixed $n")
  def risky(x: Int): Int throws Fail = if x > 0 then throw Fail() else x

  def main(args: Array[String]): Unit =
    println(ctx(1))
    given Int = 2
    println(mixed(3))
    import unsafeExceptions.canThrowAny
    println(risky(0))
    for name <- List("ctx", "mixed", "risky") do
      println(getClass.getMethods.find(_.getName == name).get.toGenericString)
