/** Type arguments of methods whose type parameters bound each other, inferred from calls (#1579). */
import scala.compiletime.summonFrom

class S[X] { type St; def get: St = null.asInstanceOf[St] }
type W[X, T] = S[X] { type St = T }
def of[X, T](x: X, t: T): W[X, T] = new S[X] { type St = T; override def get: T = t }
def get[X](s: S[X]): s.St = s.get
class In[T]; class Co[+T]; class Cn[-T]
def in[X](s: S[X]): In[s.St] = In()
def cn[X](s: S[X]): Cn[s.St] = Cn()
def co[T](t: T): Co[T] = Co()
class An; class Cat extends An; class Dog extends An

inline def nm[T]: String = summonFrom {
  case _: (T =:= Nothing) => "Nothing"
  case _: (T =:= Any) => "Any"
  case _: (T =:= Matchable) => "Matchable"
  case _: (T =:= AnyRef) => "AnyRef"
  case _: (T =:= Int) => "Int"
  case _: (T =:= String) => "String"
  case _: (T =:= An) => "An"
  case _: (T =:= Cat) => "Cat"
  case _: (T =:= Dog) => "Dog"
  case _: (T =:= (Cat | Dog)) => "Cat | Dog"
  case _: (T =:= (Int | String)) => "Int | String"
  case _: (T =:= (String | An)) => "String | An"
  case _ => "another"
}
class R[A, B, C]
inline def show[A, B, C](r: R[A, B, C]): Unit = println(s"${nm[A]}, ${nm[B]}, ${nm[C]}")

def above[A, B >: A](a: A, b: B): R[A, B, Int] = R()
def below[A, B <: A](a: A)(b: B): R[A, B, Int] = R()
def aboveCat[A, B >: Cat | A](a: A, b: B): R[A, B, Int] = R()
def contra[A, B >: Cat | A](b: Cn[B])(c: In[B]): R[A, B, Int] = R()
def three[A, B, C >: A](c: Cn[C], a: A, b: B): R[A, B, C] = R()
def animals[A <: An, B <: An & A, C >: A](a: A, b: A, c: Co[C]): R[A, B, C] = R()
def tuple[A, B <: A, C >: B](a: A, b: B, c: C): (A, B, C) = (a, b, c)
def types[A, B, C](a: A, b: B, c: C): R[A, B, C] = R()
def twice[A <: An, B <: An & A, C >: A](a: In[A], b: In[A], c: Co[C])(d: A): R[A, B, C] = R()

@main def boundedcallmembers(): Unit =
  show(above(get(of(0, 1)), Cat()))
  show(above(get(of(0, 1)), get(of(0, "a"))))
  show(above(Cat(), get(of(0, Dog()))))
  show(below(1)(get(of(0, "a"))))
  show(below("b")(get(of(0, "a"))))
  show(aboveCat(Dog(), Cat()))
  show(aboveCat(get(of(0, Dog())), get(of(0, 1))))
  show(contra(cn(of(0, Dog())))(in(of(0, An()))))
  show(animals(Dog(), Cat(), co("a")))
  show(twice(in(of(0, Dog())), in(of(0, Cat())), co("a"))(get(of(0, Cat()))))
  val (a, b, c) = tuple(get(of(0, 1)), get(of(0, 2)), get(of(0, "a")))
  show(types(a, b, c))
