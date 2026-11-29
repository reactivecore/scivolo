trait IntSink:
  def put(e: Int): Unit

class Ctors(val x: Int, val out: StringBuilder):
  def this(s: String) =
    this(s.length, new StringBuilder)
    val k = s.length * 10
    def helper(i: Int) = x + k + i
    class L:
      def run = helper(1)
    out.append(new L().run).append(' ')
    List(1, 2).map(i => helper(i)).foreach(v => out.append(v).append(' '))
    val sink: IntSink = e => out.append(helper(e)).append(' ')
    sink.put(5)
    object O:
      def get = helper(100)
    out.append(O.get).append(' ')

  def this(n: Int, m: Int) =
    this(n, new StringBuilder)
    var acc = 0
    def bump(i: Int): Unit = acc += i + x
    List(m, m).foreach(bump)
    out.append(acc).append(' ')
    def nested(i: Int): Int =
      def inner(j: Int) = j * x + m
      inner(i) + 1
    val sink: IntSink = e => out.append(nested(e)).append(' ')
    sink.put(3)

object Ctordefs:
  def main(args: Array[String]): Unit =
    println(new Ctors("abc").out.toString.trim)
    println(new Ctors(2, 7).out.toString.trim)
