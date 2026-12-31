/** Function values of traits and classes whose abstract method takes `using` or `implicit` parameters. */
trait Reader[-A] { def read(using a: A): Int; def twice(a: A): Int = read(using a) * 2 }
abstract class Writer { def write(using String, Int): Unit; def run(): Unit = write(using "a", 1) }
trait Old { def get(implicit x: Int): Int }
trait Curried { def get(using x: Int): String ?=> Int }

def apply3(r: Reader[Int]): Int = r.read(using 3)

@main def usingfunctionvalues(): Unit = {
  val typed: Reader[Int] = (x: Int) ?=> x + 1
  val inferred: Reader[String] = s ?=> s.length
  val unnamed: Reader[Int] = _ ?=> summon[Int] + 10
  println((typed.twice(1), inferred.twice("abc"), unnamed.twice(1)))
  println((apply3((x: Int) ?=> x), apply3((_: Any) ?=> 9)))
  val w: Writer = (s, i) ?=> println(s + i)
  w.run()
  val old: Old = x => x + 1
  println(old.get(using 5))
  val curried: Curried = (x: Int) ?=> (s: String) ?=> x + s.length
  given Int = 1
  given String = "s"
  println(curried.get)
}
