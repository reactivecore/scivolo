package hello

object Greeting {
  def text: String = "Hello, Scivolo!"
}

object Main {
  def main(args: Array[String]): Unit = println(Greeting.text)
}
