//> using options --fresh -classpath tests/macros/lib/macros.jar
import macrolib.Terms.*

object PackagePaths:
  val a = termTypeStructure(scala.concurrent.duration.Duration.Zero)
  val b = termTypeStructure(scala.concurrent.duration.Duration)
  val c = termTypeStructure(scala.Predef)
  val d = termTypeStructure(scala.collection.immutable.Nil)
