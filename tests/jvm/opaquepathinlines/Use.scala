import scala.compiletime.*

object Ids:
  opaque type Id = Int
  opaque type L[A] = List[A]
  inline def km[X]: String = inline erasedValue[X] match
    case _: Int => "Int"
    case _: List[Int] => "List[Int]"
    case _ => "other"
  inline def ev[X]: String = summonFrom {
    case _: (X =:= Int) => "eq"
    case _ => "ne"
  }
  inline def path: String = inline erasedValue[Ids.Id] match
    case _: Int => "Int"
    case _ => "other"
  transparent inline def tr[X](x: X): Any = inline x match
    case y: Int => "Int"
    case _ => "other"
  type M[X] = X match
    case Int => "Int"
    case _ => "other"
  val a = List(km[Id], km[Ids.Id], km[Ids.L[Ids.Id]], ev[Ids.Id], ev[Id], path)
  val b = List(tr[Ids.Id](1), tr[Id](1))
  class C { val a = List(km[Ids.Id], ev[Ids.Id]) }

object Out:
  val a = List(Ids.km[Ids.Id], Ids.ev[Ids.Id], Ids.path)

object Use:
  def main(args: Array[String]): Unit =
    println(Ids.a); println(Ids.b); println((new Ids.C).a); println(Out.a)
