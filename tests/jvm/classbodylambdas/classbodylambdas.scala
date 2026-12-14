inline def intercept(f: => Any): String = describe(f)
def describe(f: => Any): String = f.toString
def run(f: => Any): Unit = { f; () }

class classbodylambdas(suffix: String):
  class Fixture:
    val flow = List(1, 2, 3)

  run {
    new Fixture:
      {
        def text: String = flow.toString
        run(println(text))
      }
  }
  run {
    def fixture: Fixture =
      new Fixture:
        {
          def text: String = flow.toString + suffix
          run(println(text))
        }
    run(fixture)
  }
  run {
    run(new Fixture:
      val _ = intercept(println(flow.map(x => s"$x$suffix"))))
  }

object classbodylambdas:
  def main(args: Array[String]): Unit =
    new classbodylambdas("!")
