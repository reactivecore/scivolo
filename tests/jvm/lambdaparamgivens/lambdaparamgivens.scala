import scala.language.implicitConversions

/** Givens that an inner one of their name hides or not, by whether it may fit the type searched when
  * the parameters of type lambdas and of givens fit any type.
  */
class TC[F[_]](val n: String)
object TC { given c: [F[_]] => TC[F] = TC("companion") }

class Two[F[_, _]](val n: String)
object Two { given c: [F[_, _]] => Two[F] = Two("companion") }

class Up[-F[_]](val n: String)
object Up { given c: Up[[X] =>> Any] = Up("companion") }

class P[A, B](val n: String)
object P { given c: [A, B] => P[A, B] = P("companion") }

class H[F[_[_]]](val n: String)
object H { given c: [F[_[_]]] => H[F] = H("companion") }

class R[A](val n: String)
object R { given c: [A] => R[A] = R("companion") }

object Outer {
  given x: [F[_]] => TC[F] = TC("outer")
  given two: [F[_, _]] => Two[F] = Two("outer")
  given up: Up[[X] =>> Any] = Up("outer")
  given p: [A, B] => P[A, B] = P("outer")
  given h: [F[_[_]]] => H[F] = H("outer")
  given r: [A] => R[A] = R("outer")

  object Ignored { given x: TC[List] = TC("list"); val s = summon[TC[[X] =>> List[Int]]].n }
  object Swapped { given x: TC[[X] =>> List[Int]] = TC("ints"); val s = summon[TC[List]].n }
  object OtherClass { given x: TC[Option] = TC("option"); val s = summon[TC[[X] =>> List[Int]]].n }
  object Same { given x: TC[List] = TC("list"); val s = summon[TC[[X] =>> List[X]]].n }
  object Constant { given x: TC[[X] =>> String] = TC("string"); val s = summon[TC[[X] =>> Int]].n }
  object Identity { given x: TC[[X] =>> X] = TC("identity"); val s = summon[TC[[X] =>> Int]].n }
  object ToIdentity { given x: TC[List] = TC("list"); val s = summon[TC[[X] =>> X]].n }
  object Nested { given x: TC[[X] =>> List[Option[X]]] = TC("nested"); val s = summon[TC[[X] =>> List[Option[Int]]]].n }
  object NestedOther { given x: TC[[X] =>> List[Option[X]]] = TC("nested"); val s = summon[TC[[X] =>> List[Some[Int]]]].n }
  object Partial { given x: [A] => TC[[X] =>> Either[A, X]] = TC("either"); val s = summon[TC[[X] =>> Either[X, Int]]].n }
  object Flipped { given two: Two[Map] = Two("map"); val s = summon[Two[[X, Y] =>> Map[Y, X]]].n }
  object FlippedOther { given two: Two[Map] = Two("map"); val s = summon[Two[[X, Y] =>> Either[Y, X]]].n }
  object Contravariant { given up: Up[List] = Up("list"); val s = summon[Up[[X] =>> Any]].n }
  object Bounded { given x: TC[[X] =>> List[X] | Int] = TC("union"); val s = summon[TC[[X] =>> List[Int]]].n }
  object SameF { given p: [F[_], A] => P[F[A], F[String]] = P("same F"); val s = summon[P[List[Int], Option[String]]].n }
  object SameFFits { given p: [F[_], A] => P[F[A], F[String]] = P("same F"); val s = summon[P[List[Int], List[String]]].n }
  object SameFNot { given p: [F[_], A] => P[F[A], F[String]] = P("same F"); val s = summon[P[List[Int], List[Int]]].n }
  object SameFNoArgs { given p: [F[_], A] => P[F[A], F[String]] = P("same F"); val s = summon[P[List[Int], Int]].n }
  object SameA { given p: [A] => P[A, A] = P("same A"); val s = summon[P[Int, String]].n }
  object TwoArgs { given p: [F[_], A] => P[F[A], F[String]] = P("same F"); val s = summon[P[Either[Int, Int], Option[String]]].n }
  object Variant { given p: [F[+_], A] => P[F[A], F[String]] = P("variant"); val s = summon[P[Array[Int], List[String]]].n }
  object VariantFits { given p: [F[+_], A] => P[F[A], F[String]] = P("variant"); val s = summon[P[List[Int], Option[String]]].n }
  object Higher { given h: H[[F[_]] =>> F[Int]] = H("ints"); val s = summon[H[[F[_]] =>> F[String]]].n }
  object HigherIgnored { given h: H[[F[_]] =>> F[Int]] = H("ints"); val s = summon[H[[F[_]] =>> List[Int]]].n }
  object PolyFun { given r: R[[X] => X => List[X]] = R("poly"); val s = summon[R[[X] => X => List[Int]]].n }
  object PolyFunOther { given r: R[[X] => X => List[X]] = R("poly"); val s = summon[R[[X] => X => Option[X]]].n }
  object DependentFun {
    trait C { type T }
    given r: R[(c: C) => c.T] = R("dependent")
    val s = summon[R[(c: C) => Int]].n
  }
  object SingletonFun {
    given r: R[(c: String) => c.type] = R("singleton")
    val s = summon[R[(c: String) => String]].n
  }
  object ToDependentFun {
    trait C { type T }
    given r: R[(c: C) => Int] = R("function")
    val s = summon[R[(c: C) => c.T]].n
  }
  object ToSingletonFun { given r: R[Int => Int] = R("function"); val s = summon[R[(c: Int) => c.type]].n }
  object WildArray { given x: TC[Array] = TC("array"); val s = summon[TC[[X] =>> Array[? <: X]]].n }
  object WildArg { given r: R[Array[Int]] = R("ints"); val s = summon[R[Array[? >: Int <: Int]]].n }
  object Refined { given r: R[{ def m(x: String): x.type }] = R("refined"); val s = summon[R[{ def m(x: String): String }]].n }
}

/** Conversions, by the same rule. */
class M(val n: String)
object M { implicit def any[A](a: A): M = M("companion") }

object Views {
  def m(x: M): String = x.n
  implicit def v[A](x: A): M = M("outer")

  object Ignored { implicit def v(x: TC[List]): M = M("list"); val s = m(new TC[[X] =>> List[Int]]("")) }
  object Other { implicit def v(x: TC[Option]): M = M("option"); val s = m(new TC[[X] =>> List[Int]]("")) }
  object SameF { implicit def v[F[_], A](x: P[F[A], F[String]]): M = M("same F"); val s = m(new P[List[Int], Option[String]]("")) }
  object SameFFits { implicit def v[F[_], A](x: P[F[A], F[String]]): M = M("same F"); val s = m(new P[List[Int], List[String]]("")) }
  object Value { given v: Conversion[TC[List], M] = _ => M("value"); val s = m(new TC[[X] =>> List[Int]]("")) }
}

@main def lambdaparamgivens(): Unit = {
  import Outer.*
  println(s"Ignored ${Ignored.s}, Swapped ${Swapped.s}, OtherClass ${OtherClass.s}, Same ${Same.s}")
  println(s"Constant ${Constant.s}, Identity ${Identity.s}, ToIdentity ${ToIdentity.s}")
  println(s"Nested ${Nested.s}, NestedOther ${NestedOther.s}, Partial ${Partial.s}")
  println(s"Flipped ${Flipped.s}, FlippedOther ${FlippedOther.s}, Contravariant ${Contravariant.s}, Bounded ${Bounded.s}")
  println(s"SameF ${SameF.s}, SameFFits ${SameFFits.s}, SameFNot ${SameFNot.s}, SameFNoArgs ${SameFNoArgs.s}")
  println(s"SameA ${SameA.s}, TwoArgs ${TwoArgs.s}, Variant ${Variant.s}, VariantFits ${VariantFits.s}")
  println(s"Higher ${Higher.s}, HigherIgnored ${HigherIgnored.s}, PolyFun ${PolyFun.s}, PolyFunOther ${PolyFunOther.s}")
  println(s"DependentFun ${DependentFun.s}, SingletonFun ${SingletonFun.s}, Refined ${Outer.Refined.s}")
  println(s"ToDependentFun ${ToDependentFun.s}, ToSingletonFun ${ToSingletonFun.s}, WildArray ${WildArray.s}, WildArg ${WildArg.s}")
  println(s"Views: Ignored ${Views.Ignored.s}, Other ${Views.Other.s}, SameF ${Views.SameF.s}")
  println(s"SameFFits ${Views.SameFFits.s}, Value ${Views.Value.s}")
}
