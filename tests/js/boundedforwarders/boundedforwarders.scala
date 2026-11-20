package bounded

object Boundedforwarders {
  private[bounded] def hidden(): Int = 1
  def shown(): Int = hidden() + 1
  def main(args: Array[String]): Unit = println(shown())
}
