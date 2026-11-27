package ig

import scala.annotation.{experimental, MacroAnnotation}
import scala.quoted.*

class DepA
class DepB
class DepC
class DepD

object T:
  transparent inline def a(): Int = DepA().hashCode
  transparent inline def b(): Int = DepB().hashCode
  transparent inline def c(): Int = DepC().hashCode
  transparent inline def d(): Int = DepD().hashCode
  inline val k = 3
  inline def plain(x: Int): Int = x + 1

@experimental
class keep extends MacroAnnotation:
  def transform(using Quotes)(
      definition: quotes.reflect.Definition,
      companion: Option[quotes.reflect.Definition]
  ): List[quotes.reflect.Definition] = List(definition)
