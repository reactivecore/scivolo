package lib

trait TupleArity[T] { def arity: Int }
object TupleArity extends LowPriorityTupleArity {
  implicit def tupleArity2[A1, A2]: TupleArity[(A1, A2)] = new TupleArity[(A1, A2)] { def arity = 2 }
}
trait LowPriorityTupleArity {
  implicit def tupleArity1[A]: TupleArity[A] = new TupleArity[A] { def arity = 1 }
}

trait Join[T, U] { type Out }
object Join {
  type Aux[T, U, TU] = Join[T, U] { type Out = TU }
}

trait ParamConcat[T, U] { type Out; def name: String }

object ParamConcat extends LowPriority4 {
  implicit def concatUnitUnit[U]: Aux[Unit, Unit, Unit] =
    new ParamConcat[Unit, Unit] { type Out = Unit; def name = "unitUnit" }
  implicit def concatNothingNothing[U]: Aux[Nothing, Nothing, Nothing] =
    new ParamConcat[Nothing, Nothing] { type Out = Nothing; def name = "nothingNothing" }
  implicit def concatNothingUnit[U]: Aux[Nothing, Unit, Unit] =
    new ParamConcat[Nothing, Unit] { type Out = Unit; def name = "nothingUnit" }
  implicit def concatUnitNothing[U]: Aux[Unit, Nothing, Unit] =
    new ParamConcat[Unit, Nothing] { type Out = Unit; def name = "unitNothing" }
}

trait LowPriority4 extends LowPriority3 {
  implicit def concatUnitLeft[U](implicit ua: TupleArity[U]): Aux[Unit, U, U] =
    new ParamConcat[Unit, U] { type Out = U; def name = "unitLeft" }
  implicit def concatNothingLeft[U](implicit ua: TupleArity[U]): Aux[Nothing, U, U] =
    new ParamConcat[Nothing, U] { type Out = U; def name = "nothingLeft" }
}

trait LowPriority3 extends LowPriority2 {
  implicit def concatUnitRight[T](implicit ta: TupleArity[T]): Aux[T, Unit, T] =
    new ParamConcat[T, Unit] { type Out = T; def name = "unitRight" }
  implicit def concatNothingRight[T](implicit ta: TupleArity[T]): Aux[T, Nothing, T] =
    new ParamConcat[T, Nothing] { type Out = T; def name = "nothingRight" }
}

trait LowPriority2 extends LowPriority1 {
  implicit def concatTuples[T, U, TU](implicit tc: Join.Aux[T, U, TU], ta: TupleArity[T], ua: TupleArity[U]): Aux[T, U, TU] =
    new ParamConcat[T, U] { type Out = TU; def name = "tuples" }
}

trait LowPriority1 extends LowPriority0 {
  implicit def concatSingleAndTuple[T, U, TU](implicit tc: Join.Aux[Tuple1[T], U, TU], ua: TupleArity[U]): Aux[T, U, TU] =
    new ParamConcat[T, U] { type Out = TU; def name = "singleAndTuple" }
}

trait LowPriority0 {
  type Aux[T, U, TU] = ParamConcat[T, U] { type Out = TU }

  implicit def concatSingleAndSingle[T, U, TU](implicit tc: Join.Aux[Tuple1[T], Tuple1[U], TU]): Aux[T, U, TU] =
    new ParamConcat[T, U] { type Out = TU; def name = "singleAndSingle" }
}
