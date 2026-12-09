package ngl

import scala.annotation.implicitNotFound
import scala.util.NotGiven

class Cap

@implicitNotFound("resourceScope cannot be started here")
opaque type NoScope = Unit

object NoScope:
  given noScope(using NotGiven[Cap]): NoScope = ()

def supervised[T](f: Cap ?=> T): T = f(using Cap())
def resourceScope[T](f: => T)(using NoScope): T = f
