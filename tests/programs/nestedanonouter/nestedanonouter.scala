//> using scala 3.9.0
// An anonymous class in an anonymous class's constructor calling a local method of the enclosing method.
class H(val k: Int):
  def c(n: Int): Int =
    def info(x: Int): Int = x + k + n
    var out = 0
    new AnyRef:
      new AnyRef:
        List(1).foreach(x => out += info(x))
      List(2).foreach(x => out += info(x))
    out

@main def nestedanonouter(): Unit = println(H(10).c(100))
