// A local trait whose method uses a captured value and overrides a concrete method of a library trait: the class
// mixing it in gets one forwarder, to the local trait's method (#1144); also inlined from the library.
object librarytopoverride {
  def outer(b: Int): Int = {
    trait B extends Top { override def z: Int = b + 1 }
    class K extends B
    new K().z + (new K(): Top).z
  }

  def main(args: Array[String]): Unit = {
    val x = 3
    println((outer(3), Lib.outer(x)))
  }
}
