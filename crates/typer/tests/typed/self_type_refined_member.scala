trait Self {
  type E
  def e: E
}
trait UsesSelf { self: Self { type E = Int } =>
  def plus: Int = e + 1
}
class SelfImpl extends Self with UsesSelf { type E = Int; def e = 41 }

object Test {
  def main(args: Array[String]): Unit = println(new SelfImpl().plus)
}
