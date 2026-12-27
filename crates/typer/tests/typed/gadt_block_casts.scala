enum Eq[A, B] { case Refl[C]() extends Eq[C, C] }
import Eq.Refl
enum Ty[T] { case TInt extends Ty[Int] }
import Ty.TInt

object Test {
  def alias[A, B](e: Eq[A, B], a: A): B = e match { case Refl() => { val x: a.type = a; x } }
  def outer[A, B](e: Eq[A, B], a: A): B = e match { case Refl() => { println("s"); a } }
  def nested[A, B](e: Eq[A, B], a: A): B = e match { case Refl() => { val y = 1; { val x: a.type = a; x } } }
  def bounded[A, B, M >: A <: B](a: A): B = { val x: a.type = a; x }
  def widened[A, B, M >: A <: B](a: A): B = { val x: A = a; x }
  def constant[T](t: Ty[T]): T = t match { case TInt => { val x: 1 = 1; x } }
  def primitive[T](t: Ty[T], v: T): Int = t match { case TInt => { val x: v.type = v; x } }
  def branches[A, B](e: Eq[A, B], a: A): B = e match {
    case Refl() => { val x: a.type = a; if x == null then x else { val z: x.type = x; z } }
  }

  def all[B](b: B*): Seq[B] = b
  def boundedSeq[A, B, M >: A <: B](a: A*): Seq[B] = { def v(b: B*): Seq[B] = b; v(a*) }
  def repeated[A, B](e: Eq[A, B], a: A*): Seq[B] = e match { case Refl() => all[B](a*) }
  def seq[A, B](e: Eq[A, B], a: Seq[A]): Seq[B] = e match { case Refl() => all[B](a*) }
}
