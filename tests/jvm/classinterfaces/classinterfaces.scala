/** What class files list for reflection: the interfaces of a class with a super call to a Java
  * interface, after the ones they extend; no static forwarder to a member a later parent declares
  * abstract. */
class ByLength extends Ordering[String]:
  def compare(a: String, b: String) = a.length - b.length

trait A { def f: Int = 1 }
trait B extends A
trait I { def f: Int }
class Mixed extends B with Ordering[Int] with Serializable { def compare(a: Int, b: Int) = 0 }

object Abstract extends A with I
object Concrete extends I with A

@main def classinterfaces(): Unit =
  println(classOf[ByLength].getInterfaces.toList)
  println(classOf[Mixed].getInterfaces.toList)
  for name <- List("Abstract", "Concrete") do
    println(Class.forName(name).getMethods.count(_.getName == "f"))
