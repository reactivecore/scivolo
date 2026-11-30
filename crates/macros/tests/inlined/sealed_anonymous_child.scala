//> using options --fresh -classpath tests/macros/lib/macros.jar

import scala.compiletime.summonFrom
import scala.deriving.Mirror

object SealedAnonymousChild:
  inline def isSum[A]: Boolean = summonFrom {
    case _: Mirror.SumOf[A] => true
    case _ => false
  }
  val a = macrolib.AnonymousChild.make
  val b = isSum[macrolib.AnonymousChild]
