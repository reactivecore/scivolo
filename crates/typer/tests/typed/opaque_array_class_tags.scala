import scala.reflect.ClassTag

object lib:
  opaque type Arr[+T] = Array[? <: T]
  opaque type Ints = Array[Int]
  opaque type Lists = Array[List[Int]]

  object Arr:
    def apply[T](xs: T*)(using ClassTag[T]): Arr[T] = Array(xs*)

object Main:
  import lib.*
  val nested = Arr(Arr("a"))
  val tags = (summon[ClassTag[Arr[String]]], summon[ClassTag[Arr[Arr[Int]]]])
  val more = (summon[ClassTag[Ints]], summon[ClassTag[Lists]])
