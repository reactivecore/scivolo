//> using options --fresh -classpath tests/macros/lib/macros.jar
package scala.concurrent

import macrolib.Terms.*

object ClauseProbe:
  val a = termTypeStructure(duration.Duration)
  val b = termTypeStructure(duration.Duration.Zero)
  val c = typeStructure[duration.Duration]
  val d = termTypeStructure(concurrent.duration.Duration)
  val e = termTypeStructure(math.Pi)
