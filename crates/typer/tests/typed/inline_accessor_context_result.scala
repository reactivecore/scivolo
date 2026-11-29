object O:
  inline def foo: String = bar(using 4)
  private def bar: Int ?=> String = "baz"

trait App(init: Array[String] ?=> Unit):
  inline def main(args: Array[String]): Unit = init(using args)
