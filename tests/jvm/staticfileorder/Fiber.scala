import scala.annotation.static

class Fiber(val name: String)

object Fiber:
  @static val prefix = "fiber "
  @static val RightUnit = Right(())
