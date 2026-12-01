import scala.compiletime.testing.typeChecks
import scala.util.NotGiven

trait Unsupervised
trait Scope
object Scope:
  given noScope(using NotGiven[Unsupervised]): Scope = new Scope {}

def resourceScope(f: => Unit)(using Scope): Unit = f
def supervised(f: Unsupervised ?=> Unit): Unit = f(using new Unsupervised {})

object typechecksnotgiven:
  def main(args: Array[String]): Unit =
    println(typeChecks("supervised { resourceScope { } }"))
    println(typeChecks("resourceScope { resourceScope { } }"))
