package sdb3.excluded

object Conversions:
  implicit class Rich(val x: Int):
    def twice: Int = x * 2
  implicit def Rich(a: String, b: Int): Rich = new Rich(b)

  class summoner
  given summoner(using s: String): Int = s.length

trait Functor[F[X]]:
  def inner[K[Q]](k: K[Int]): Int = 0

def lift[G[Y] <: List[Y], H[Z]](g: G[Int]): Int = g.size

enum Op(val f: Int => Int):
  case Inc extends Op(x => x + 1)
  case Scale extends Op({ val by = 2; y => y * by })

object Unicode:
  def m(a: Int, 𝔸: Int): Int = a
