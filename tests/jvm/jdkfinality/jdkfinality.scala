import java.security.AccessControlException

class Denied extends AccessControlException("denied")

class Coded(val code: Int) extends AccessControlException(s"code $code", null):
  override def getMessage: String = s"<${super.getMessage}>"

abstract class Permitted extends AccessControlException("permitted"):
  override def getPermission(): java.security.Permission

class Cell[T](var value: T)

case class Precise[T <: java.math.MathContext](cell: Cell[T])

@main def jdkfinality =
  val e: AccessControlException = new Denied
  println(e.getMessage)
  println(e.getPermission)
  val anonymous: SecurityException = new AccessControlException("anonymous") {}
  println(anonymous.getMessage)
  try throw new Coded(3)
  catch case a: AccessControlException => println(a.getMessage)
  (e: Throwable) match
    case d: Denied => println("denied")
    case _ => println("other")
  val permitted = new Permitted { override def getPermission() = null }
  println(permitted.getPermission)
  val precise = Precise(new Cell(new java.math.MathContext(2)))
  (precise: Any) match
    case Precise(cell) => cell.value = new java.math.MathContext(3)
  println(precise.cell.value.getPrecision)
