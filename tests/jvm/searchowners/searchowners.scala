import scala.compiletime.*
import searchowners.*

trait Traced[T] { def path: String }
object Traced {
  given traced: [T] => (t: Trace) => Traced[T] = new Traced[T] { def path = t.path }
  inline given list: [T] => Traced[List[T]] = {
    val nested = summonInline[Trace]
    new Traced[List[T]] { def path = nested.path }
  }
}

inline def inVal: String = { val trace = summonInline[Trace]; trace.path }
inline def inPattern: String = { val trace: Trace = summonFrom { case t: Trace => t }; trace.path }
inline def inDef: String = { def inner = { val x = summonInline[Trace].path; x }; inner }
inline def inLambda: String = List(1).map(_ => { val mapped = summonInline[Trace]; mapped.path }).head
inline def throughGiven[T]: String = { val traced = summonInline[Traced[T]]; traced.path }
inline def inTuple: String = { val both = summonAll[(Trace, Traced[Int])]; both._1.path + " " + both._2.path }

class Caller { val member = inVal }

@main def searchownersMain(): Unit = {
  val local = inVal
  println(local)
  println(inPattern)
  println(inDef)
  println(inLambda)
  println(throughGiven[Int])
  println(throughGiven[List[Int]])
  println(inTuple)
  println(new Caller().member)
}
