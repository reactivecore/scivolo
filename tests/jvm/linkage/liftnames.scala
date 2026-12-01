package liftnames

class LogVisitor(val name: String, val log: String => Unit = s => println(s"log: " + s))

class A(n: Int):
  new AnyRef:
    List(1).foreach(x => println(x + n))
  List(2).foreach(x => println(x + n))

class H(val k: Int):
  def c(n: Int): Int =
    var out = 0
    new AnyRef:
      new AnyRef:
        List(1).foreach(x => out += x + n)
      List(2).foreach(x => out += x + n)
    out
