class NestedAnonOrder:
  def d(n: Int): Int =
    var out = 0
    new AnyRef:
      val first = n
      val run = (s: Int) => new AnyRef { List(1).foreach(x => out += x + s + n) }
      run(3)
    new AnyRef:
      List(2).foreach(x => out += x + n)
    out
