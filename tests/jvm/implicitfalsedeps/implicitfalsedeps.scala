trait Result[A]
trait Less[N]
trait Not[P]
trait Size[P]
trait Validate[T, P] { type R; final type Res = Result[R] }
object Validate:
  type Aux[T, P, R0] = Validate[T, P] { type R = R0 }
  type Plain[T, P] = Aux[T, P, P]
  implicit def lessValidate[N]: Plain[Int, Less[N]] = new Validate[Int, Less[N]] { type R = Less[N] }
  implicit def notValidate[T, P, R](implicit v: Aux[T, P, R]): Aux[T, Not[P], Not[v.Res]] =
    new Validate[T, Not[P]] { type R = Not[v.Res] }
  implicit def sizeValidate[T, P, RP](implicit v: Aux[Int, P, RP], ev: T => Iterable[?]): Aux[T, Size[P], Size[v.Res]] =
    new Validate[T, Size[P]] { type R = Size[v.Res] }

object Implicitfalsedeps:
  def main(args: Array[String]): Unit =
    ShowTypes.show(implicitly[Validate[List[Int], Size[Not[Less[3]]]]]).foreach(println)
