//> using scala 3.9.0

object O
case object C

object Casts:
  val s: String = "a"
  def union: O.type | Null = null.asInstanceOf[O.type | Null]
  def inter: O.type & AnyRef = null.asInstanceOf[O.type & AnyRef]
  def single: O.type = null.asInstanceOf[O.type]
  def caseObj: C.type = null.asInstanceOf[C.type]
  def term: s.type = null.asInstanceOf[s.type]
  def lit: "a" = null.asInstanceOf["a"]
  def unionTerm: s.type | Null = null.asInstanceOf[s.type | Null]
  def bounded[X <: O.type]: X = null.asInstanceOf[X]
  def local: AnyRef =
    object L
    null.asInstanceOf[L.type | Null]

@main def nullsingletoncasts =
  println(Casts.union)
  println(Casts.inter)
  println(Casts.single)
  println(Casts.caseObj)
  println(Casts.term)
  println(Casts.lit)
  println(Casts.unionTerm)
  println(Casts.bounded[O.type])
  println(Casts.local)
