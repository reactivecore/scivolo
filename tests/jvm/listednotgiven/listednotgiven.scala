import scala.compiletime.testing.typeCheckErrors
import scala.util.NotGiven
trait U
trait Scope
object Scope:
  given s(using NotGiven[U]): Scope = new Scope {}
def scoped(f: => Unit)(using Scope): Unit = f
def sup(f: U ?=> Unit): Unit = f(using new U {})
@main def test(): Unit =
  typeCheckErrors("sup { scoped { } }").foreach(e => println(e.message))
