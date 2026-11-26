package varargssam

object Overloaded {
  def call(f: Joiner): String = Joiner.call(f)
  def call(f: Int => String): String = f(1)

  def run(): String = call((n, parts) => n.toString + parts.length)
}
