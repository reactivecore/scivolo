trait Streams[S]
sealed trait G[+T, -R]
case class S[A, P[_]](s: Streams[A], p: P[String]) extends G[Unit, Int]

def f(r: G[?, ?]): G[?, ?] =
  r match
    case S(s, p) => S(s, p)
    case _       => r
