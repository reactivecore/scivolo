enum Eq[A, B] { case Refl[C]() extends Eq[C, C] }
import Eq.Refl
enum Ty[T] {
  case TInt extends Ty[Int]
  case TString extends Ty[String]
}
import Ty.*

/** Blocks that end in a value of a singleton type. */
object Blocks {
  def alias[A, B](e: Eq[A, B], a: A): B = e match { case Refl() => { val x: a.type = a; x } }
  def outer[A, B](e: Eq[A, B], a: A): B = e match { case Refl() => { println("effect"); a } }
  def nested[A, B](e: Eq[A, B], a: A): B = e match {
    case Refl() => { val y = 1; { val x: a.type = a; x } }
  }
  def branches[A, B](e: Eq[A, B], a: A): B = e match {
    case Refl() => { val x: a.type = a; if x == null then x else { val z: x.type = x; z } }
  }
  def member[A, B](e: Eq[A, B], a: A): B = e match {
    case Refl() => { object O { val v: a.type = a }; O.v }
  }
  def bounded[A, B, M >: A <: B](a: A): B = { val x: a.type = a; x }
  def widened[A, B, M >: A <: B](a: A): B = { val x: A = a; x }
  def constant[T](t: Ty[T]): T = t match {
    case TInt => { println("one"); val x: 1 = 1; x }
    case TString => { println("a"); val x: "a" = "a"; x }
  }
  def primitive[T](t: Ty[T], v: T): Int = t match {
    case TInt => { val x: v.type = v; x + 1 }
    case TString => { val x: v.type = v; x.length }
  }
  def unboxed[T](t: Ty[T], v: T): Int = t match {
    case TInt => { val x: v.type = v; x }
    case TString => 0
  }
}

/** Sequences passed on as repeated arguments. */
object Sequences {
  def all[B](b: B*): Seq[B] = b
  def bounded[A, B, M >: A <: B](a: A*): Seq[B] = { def v(b: B*): Seq[B] = b; v(a*) }
  def repeated[A, B](e: Eq[A, B], a: A*): Seq[B] = e match { case Refl() => all[B](a*) }
  def seq[A, B](e: Eq[A, B], a: Seq[A]): Seq[B] = e match { case Refl() => all[B](a*) }
  def byName[A, B](e: Eq[A, B], a: => List[A]): Seq[B] = e match { case Refl() => all[B](a*) }
  def java[T](t: Ty[T], a: List[T]): String = t match {
    case TString => String.join(",", a*)
    case TInt => ""
  }
  def ints(i: Int*): Int = i.sum
  def overloaded(b: Int*): CharSequence = "ints " + b.sum
  def overloaded(b: String*): String = "strings " + b.mkString
  def forms[T](t: Ty[T], a: List[T]): List[Any] = t match {
    case TInt => List(ints(a*), ints(i = a*), overloaded(a*), _root_.java.util.Arrays.asList(a*))
    case TString => List(overloaded(a*), _root_.java.util.Arrays.asList[CharSequence](a*))
  }
}

/** Values of a value class taken as a type parameter: boxed. */
class Meters(val value: Int) extends AnyVal { override def toString: String = s"${value}m" }
object ValueClasses {
  def direct[A](e: Eq[A, Meters], m: Meters): A = e match { case Refl() => m }
  def block[A](e: Eq[A, Meters], m: Meters): A = e match { case Refl() => { println("block"); m } }
  def alias[A](e: Eq[A, Meters], m: Meters): A = e match { case Refl() => { val x: m.type = m; x } }
  def back[A](e: Eq[A, Meters], a: A): Int = e match { case Refl() => { val x: a.type = a; x.value } }
  def list[A](e: Eq[A, Meters], m: Meters): List[A] = e match { case Refl() => List[A](m) }
}

object gadtblockcasts {
  def main(args: Array[String]): Unit = {
    import Blocks.*
    val r = Refl[Int]()
    println(List(alias(r, 1), outer(r, 2), nested(r, 3), branches(r, 4), member(r, 5)))
    println(List(bounded[Int, Any, Int](6), widened[Int, Any, Int](7), constant(TInt), constant(TString)))
    println(List(primitive(TInt, 8), primitive(TString, "abc"), unboxed(TInt, 9)))
    println(Sequences.bounded[Int, Any, Int](1, 2))
    println(Sequences.repeated(r, 1, 2))
    println(Sequences.seq(r, List(1, 2)))
    println(Sequences.byName(r, List(1, 2)))
    println(Sequences.java(TString, List("a", "b")))
    println(Sequences.forms(TInt, List(1, 2)) ++ Sequences.forms(TString, List("a", "b")))
    val m = Refl[Meters]()
    println(List(ValueClasses.direct(m, Meters(1)), ValueClasses.block(m, Meters(2)), ValueClasses.alias(m, Meters(3))))
    println(ValueClasses.back(m, Meters(4)))
    println(ValueClasses.list(m, Meters(5)))
  }
}
