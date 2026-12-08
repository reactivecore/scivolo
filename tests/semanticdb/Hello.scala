package hello

object Hello:
  def greeting(name: String): String = s"Hello, $name: ä€😀"

  @main def run(): Unit = println(greeting("world"))
