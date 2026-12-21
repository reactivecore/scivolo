import scala.quoted.*

trait Layer[-In, +Out]
trait Con[-A]
type Flip[A, B] = Layer[B, A]
type Same[A, B] = Layer[A, B]
type One[A] = Layer[A, Int]
type Declared[+A, -B] = Layer[B, A]
type Twice[A, B] = Flip[B, A]
type Again[A, B] = Flip[A, B]
type Matched[A] = A match
  case Int => Con[A]
  case String => Con[A]
object Opaques:
  opaque type Sink[-A] = Con[A]
  opaque type Plain[A] = Con[A]
trait Abstract:
  type F[-_]
  type G[_]
val abs: Abstract = new Abstract {}

/** Type variables of quote patterns at the variance of the type constructor as written. */
object M:
  inline def types(inline l: Any): String = ${ impl('l) }
  def impl(l: Expr[Any])(using Quotes): Expr[String] =
    def show[T: Type]: String = Type.show[T]
    Expr(List(
      l match { case '{ $l: Flip[a, b] } => s"flip ${show[a]} ${show[b]}" },
      l match { case '{ $l: Same[a, b] } => s"same ${show[a]} ${show[b]}" },
      l match { case '{ $l: One[a] } => s"one ${show[a]}" },
      l match { case '{ $l: Declared[a, b] } => s"declared ${show[a]} ${show[b]}" },
      l match { case '{ $l: Twice[a, b] } => s"twice ${show[a]} ${show[b]}" },
      l match { case '{ $l: Again[a, b] } => s"again ${show[a]} ${show[b]}" }
    ).mkString("\n"))

  inline def of[T]: String = ${ ofImpl[T] }
  def ofImpl[T: Type](using Quotes): Expr[String] =
    def show[T: Type]: String = Type.show[T]
    Expr(Type.of[T] match
      case '[Flip[a, b]] => s"flip ${show[a]} ${show[b]}"
      case '[Con[One[a]]] => s"nested one ${show[a]}"
      case '[Con[Flip[a, b]]] => s"nested flip ${show[a]} ${show[b]}"
      case '[Con[Matched[a]]] => s"matched ${show[a]}"
      case '[Opaques.Sink[a]] => s"sink ${show[a]}"
      case '[Opaques.Plain[a]] => s"plain ${show[a]}"
      case '[abs.F[a]] => s"F ${show[a]}"
      case '[abs.G[a]] => s"G ${show[a]}"
      case _ => "none")

  inline def in[F[-_], T]: String = ${ inImpl[F, T] }
  def inImpl[F[-_]: Type, T: Type](using Quotes): Expr[String] = Type.of[T] match
    case '[F[a]] => Expr("in " + Type.show[a])

  inline def invariant[F[_], T]: String = ${ invariantImpl[F, T] }
  def invariantImpl[F[_]: Type, T: Type](using Quotes): Expr[String] = Type.of[T] match
    case '[F[a]] => Expr("invariant " + Type.show[a])
