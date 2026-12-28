class marked extends scala.annotation.StaticAnnotation

class T(val name: String):
  trait B[X]:
    def owner: String = name
  class C(val n: Int):
    def owner: String = s"$name$n"
    class D:
      def owner: String = s"$name$n!"
  case class K(n: Int):
    def owner: String = s"$name$n?"
  type Alias = C
  object Inner:
    class E:
      def owner: String = s"$name inner"

object A:
  object a extends T("a")
  val b = new T("b")
  val other = new T("other")
  val r: a.B[Int] = new (a.type @unchecked)#B { def z = 1 }
  val s: b.B[Int] = new (b.type @unchecked)#B[Int] { def z = 1 }
  val c: b.C = new (b.type @unchecked)#C(1)
  val twice: b.C = new (b.type @unchecked @marked)#C(2)
  val alias: b.C = new (b.type @marked)#Alias(3)
  val inner: a.Inner.E = new (a.Inner.type @marked)#E
  val k: (b.type @unchecked)#K = b.K(1)

  def member(t: T): t.C = new (t.type @unchecked)#C(4)
  def mixed(t: T): t.B[Int] = new (t.type @unchecked)#B[Int] {}
  def nested(t: T)(c: t.C): c.D = new (c.type @unchecked)#D
  def typed(x: (b.type @unchecked)#C): b.C = x

class U extends T("u"):
  def self: C = new (this.type @unchecked)#C(5)

def matched(x: Any): String = x match
  case c: (A.b.type @unchecked)#C => c.owner
  case b: (A.b.type @unchecked)#B[?] => b.owner
  case (k: (A.b.type @marked)#K) => k.owner
  case _ => "none"

trait G[X]:
  class I(val x: X)
  type Elems = List[X]

type AnyC = (T @unchecked)#C
type Ints = (G[Int] @unchecked)#Elems
type TwiceC = ((T @unchecked) @marked)#C

def ofClass(x: Any): String = x match
  case c: (T @unchecked)#C => c.owner
  case _: (G[Int] @unchecked)#I => "I"
  case _ => "none"

type Path = A.b.type
type MarkedPath = A.b.type @marked

def ofAlias(x: Any): String = x match
  case c: Path#C => c.owner
  case k: MarkedPath#K => k.owner
  case b: (Path @marked)#B[?] => b.owner
  case _ => "none"

@main def annotatedprefix(): Unit =
  println((A.r.owner, A.s.owner))
  println((A.c.owner, A.twice.owner, A.alias.owner, A.inner.owner))
  val t = T("t")
  println((A.member(t).owner, A.mixed(t).owner, A.nested(t)(A.member(t)).owner))
  println((A.typed(A.c).owner, U().self.owner))
  println((matched(A.c), matched(A.s), matched(A.k), matched(1)))
  println((matched(A.other.C(1)), matched(A.r), matched(A.mixed(A.other)), matched(A.other.K(1))))
  println((A.c.isInstanceOf[(A.b.type @unchecked)#C], A.k == A.b.K(1), A.k.copy(n = 2).owner))
  println(summon[(A.b.type @unchecked)#C =:= A.b.C] != null)
  val ints: Ints = List(5)
  val twice: TwiceC = A.c
  println((ints.head + 1, twice.owner, ofClass(A.c), ofClass(A.other.C(1)), ofClass({ val g = new G[Int] {}; new g.I(1) }), ofClass(1)))
  println((summon[AnyC =:= T#C] != null, Array[(T @unchecked)#C](A.c, A.other.C(2)).map(_.owner).toList))
  println((ofAlias(A.c), ofAlias(A.k), ofAlias(A.s)))
  println((ofAlias(A.other.C(1)), ofAlias(A.other.K(1)), ofAlias(A.r)))
