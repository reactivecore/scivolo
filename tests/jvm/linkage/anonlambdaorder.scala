class AnonLambdaOrder(k: Int):
  def c(n: Int): Int =
    var out = 0
    List(5).foreach(x => out += x)
    new AnyRef:
      List(2).foreach(x => out += x + n)
      new AnyRef:
        List(1).foreach(x => out += x + n)
    List(6).foreach(x => out += x)
    List(7).foreach(x => new AnyRef { List(3).foreach(y => out += x + y) })
    out
