import scala.compiletime.summonInline

trait Sink[-A] { def put(a: A): String }

inline def feed[T](s: T): String = inline s match
  case s: Sink[a] => s.put(summonInline[Int <:< a](1))

@main def contrabinders(): Unit =
  val s: Sink[Int] & Sink[String] = new Sink[Int | String] {
    def put(a: Int | String): String = a match
      case i: Int    => "int " + (i + 1)
      case s: String => "string " + s.length
  }
  println(feed(s))
