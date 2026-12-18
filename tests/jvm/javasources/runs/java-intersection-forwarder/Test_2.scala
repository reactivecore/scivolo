trait T extends J_1

class C extends T

object Test {
  def main(args: Array[String]): Unit = {
    val y: Cloneable & java.io.Serializable = new Cloneable with java.io.Serializable {}
    println(new C().foo(y))
    val declared = classOf[C].getDeclaredMethods.filter(_.getName == "foo")
    println(declared.map(_.getParameterTypes.map(_.getName).mkString(",")).sorted.mkString(";"))
  }
}
