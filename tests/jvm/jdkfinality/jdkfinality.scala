import java.security.AccessControlException

class Denied extends AccessControlException("denied")

class Coded(val code: Int) extends AccessControlException(s"code $code", null):
  override def getMessage: String = s"<${super.getMessage}>"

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
