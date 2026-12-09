import Conversion.{into, underlying}

class Keyword(val str: String)

object Test:
  type KW = into[Keyword]
  def h(x: into[Keyword] | String): Keyword | String = x
  def g(x: KW & AnyRef): Keyword = x
  def m(f: (into[Keyword] | String) => Int): Int = f("a")
  val n = m(x => (x: Keyword | String) match
    case k: Keyword => k.str.length
    case s: String => s.length)
  class C(val c: into[Keyword] | String):
    def get: Keyword | String = c
  val s3: Set[into[Keyword] | String] = Set("a", "b")
  val s4: Set[Keyword | String] = s3.map(_.underlying)
