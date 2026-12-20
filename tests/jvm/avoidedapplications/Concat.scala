package concat

case class Res[+A](value: A, rest: Int):
  def map[B](f: A => B): Res[B] = Res(f(value), rest)

enum Att[+A]:
  case Ok[A](a: A) extends Att[A]
  case Bad(msg: String) extends Att[Nothing]

  def map[B](f: A => B): Att[B] = flatMap(a => Ok(f(a)))
  def flatMap[B](f: A => Att[B]): Att[B] = this match
    case Ok(a)  => f(a)
    case Bad(m) => Bad(m)

trait Dec[+A]:
  def decode(i: Int): Att[Res[A]]

trait Cod[A] extends Dec[A]

class FlatConcat[A <: Tuple, B <: Tuple](codecA: Cod[A], f: A => Cod[B]) extends Cod[Tuple.Concat[A, B]]:
  def decode(i: Int) =
    codecA
      .decode(i)
      .flatMap:
        case Res(a, rem) =>
          f(a).decode(rem).map(_.map(b => a ++ b))

class Const[A](a: A) extends Cod[A]:
  def decode(i: Int) = Att.Ok(Res(a, i + 1))

def test(): Unit =
  println(FlatConcat(Const((1, 2)), (a: (Int, Int)) => Const(Tuple1("x"))).decode(0))
