import scala.quoted.*

object QuotedMatchAliases:
  type Join[X <: Tuple, +Y <: Tuple] <: Tuple = X match
    case EmptyTuple => Y
    case h *: t     => h *: Join[t, Y]
  type Pair[A] = (A, A)

  def concat(using Quotes): Any = quotes.reflect.TypeRepr.of[Tuple.Concat]
  def mapped(using Quotes): Any = quotes.reflect.TypeRepr.of[Tuple.Map]
  def join(using Quotes): Any = quotes.reflect.TypeRepr.of[Join]
  def pair(using Quotes): Any = quotes.reflect.TypeRepr.of[Pair]
  def tree(using Quotes): Any = quotes.reflect.TypeTree.of[Tuple.Concat]
  def direct(using Quotes): Any = Type.of[Tuple.Concat]
