import scala.language.implicitConversions

trait Length[T]:
  def lengthOf(obj: T): Long

object Length:
  implicit def lengthOfSeq[S <: Seq[?]]: Length[S] = new Length[S]:
    def lengthOf(seq: S): Long = seq.length.toLong

class HaveWord
class NotWord

final class HaveResult[A](left: A):
  infix def length(expected: Long)(implicit len: Length[A]): Boolean = len.lengthOf(left) == expected

trait Matchers:
  val have = new HaveWord
  extension [T](left: T) infix def should(h: HaveWord): HaveResult[T] = new HaveResult(left)
  extension [T](left: T) infix def should(n: NotWord): String = "not"

final class Verb(s: String):
  infix def should(body: => Unit): Unit = body

class Spec extends Matchers:
  implicit def toVerb(s: String): Verb = Verb(s)
  "a list" should:
    val results: List[IndexedSeq[Byte]] = List(IndexedSeq(1.toByte))
    println(results should have length 1)
