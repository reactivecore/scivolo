import scala.quoted.*

object M:
  opaque type O = Int
  opaque type B[A] <: Seq[A] = List[A]
  given ord: Ordering[O] = Ordering.Int
  def pI(using Quotes): Expr[String] =
    import quotes.reflect.*
    val o = TypeRepr.of[O]
    val b = TypeRepr.of[B[O]]
    val m = Type.of[B[O]] match { case '[Seq[t]] => Type.show[t]; case _ => "?" }
    Expr(List(o =:= TypeRepr.of[Int], o <:< TypeRepr.of[Int], TypeRepr.of[Int] <:< o, o.typeSymbol.name, o.show, o.dealias.show,
      b.show, b <:< TypeRepr.of[List[Int]], b =:= TypeRepr.of[B[Int]], b.typeSymbol.name, m,
      Expr.summon[Ordering[O]].map(_.show), Implicits.search(TypeRepr.of[Ordering[O]]) match { case s: ImplicitSearchSuccess => s.tree.show; case _ => "none" },
      summon[Type[O]] match { case '[Int] => "int"; case _ => "op" },
      TypeRepr.of[M.O].show, TypeRepr.of[M.O] =:= TypeRepr.of[Int], TypeRepr.of[M.this.O].show,
      TypeTree.of[O].show, TypeTree.of[O].symbol.name).mkString(" "))
  inline def p: String = ${ pI }
