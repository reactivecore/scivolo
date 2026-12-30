trait Sam:
  def go(x: Int): Int

class Counter:
  private var sum = 0
  def add(x: Int): Int =
    sum += x
    sum

def pick(positive: Boolean)(x: Int): Int = if positive then x else -x
def counter: Counter =
  println("counter")
  Counter()

def m(s: Sam): Int = s.go(3)
def m(s: String): Int = 0
def r(run: Runnable): String =
  run.run()
  "run"
def r(s: String): String = "string"

@main def blocksams =
  println(m { println("block"); pick(true) })
  println(m { val k = 2; (x: Int) => x * k })
  println(m { println("outer"); { println("inner"); val k = 3; (x: Int) => x * k } })
  println(m { val c = counter; c.add })
  println(r { println("block"); () => println("body") })
