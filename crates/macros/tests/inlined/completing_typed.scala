//> using options --fresh -classpath tests/macros/lib/macros.jar
import scala.compiletime.testing.{Error, typeCheckErrors}

object CompletingTyped:
  val a: List[Error] = typeCheckErrors("macrolib.Symbols.owners")
  def f: List[Error] = typeCheckErrors("macrolib.Symbols.owners")
  val b = typeCheckErrors("macrolib.Symbols.flagsOf[Option[Int]]")
  val c = typeCheckErrors("case class E(s: String); macrolib.Symbols.flagsOf[E]")
  val d = macrolib.Symbols.owners
  def g = macrolib.Symbols.owners
