class C { def z(): Any = 1 }
object RefParens {
  type H = C { def z: Int }
  def main(args: Array[String]): Unit = println("ran")
}
