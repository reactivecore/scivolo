import scala.annotation.experimental

@experimental class Marked
object Marked

@experimental("why") case class Reasoned(x: Int)

object Outer:
  @experimental class Inner
  object Inner

class Plain
object Plain
