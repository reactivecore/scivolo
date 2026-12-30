/** What class files list for reflection: the interfaces of a class with a super call to a Java
  * interface, after the ones they extend; no static forwarder to a method a later parent declares
  * abstract, but to a value. */
class ByLength extends Ordering[String]:
  def compare(a: String, b: String) = a.length - b.length

trait A { def f: Int = 1; val v: Int = "a".length; var r: Int = 2; lazy val l: Int = 3 }
trait B extends A
trait I { def f: Int; def v: Int; def r: Int; def l: Int }
class Mixed extends B with Ordering[Int] with Serializable { def compare(a: Int, b: Int) = 0 }

object Abstract extends A with I
object Concrete extends I with A

@main def classinterfaces(): Unit =
  println(classOf[ByLength].getInterfaces.toList)
  println(classOf[Mixed].getInterfaces.toList)
  for name <- List("Abstract", "Concrete") do
    println(Class.forName(name).getMethods.map(_.getName).filter(_.length == 1).sorted.toList)
