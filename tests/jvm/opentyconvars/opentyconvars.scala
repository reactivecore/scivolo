// Type constructor variables that an implicit search leaves without a bound.
import scala.compiletime.testing.typeChecks
import scala.util.NotGiven

class Co[+T](val text: String)
def co[T](text: String): Co[T] = Co[T](text)
given anyCo: [T] => Co[T] = Co("any")
transparent inline given arrayCo: Co[Array[Int]] = co("array")
def ofCo[F[_]](using x: Co[F[Int]]): String = x.text

class In[-T](val text: String)
given anyIn: In[Any] = In("any")

class Inv[T](val text: String)
given anyInv: [T] => Inv[T] = Inv("any")
given optionInv: [T] => Inv[Option[T]] = Inv("option")
def ofInv[F[X] <: Iterable[X]](using x: Inv[F[Int]]): String = x.text
def ofBinary[F[_, _]](using x: Inv[F[Int, String]]): String = x.text
class Absent[T]
def ofNone[F[_]](using x: NotGiven[Absent[F[Int]]]): String = "none"

// A later clause determines the constructor.
class Tycon[F[_]](val text: String)
given anyTycon: [F[_]] => Tycon[F] = Tycon("any")
given optionTycon: Tycon[Option] = Tycon("option")
class Binary[F[_, _]](val text: String)
given eitherBinary: Binary[Either] = Binary("either")
def clauses[F[_]](using x: In[F[Int]])(using y: Tycon[F]): String = x.text + " " + y.text
def params[F[_]](using x: In[F[Int]], y: Tycon[F]): String = x.text + " " + y.text
def binary[F[_, _]](using x: In[F[Int, String]])(using y: Binary[F]): String = x.text + " " + y.text

// The result type determines it, or it is `Nothing`.
def values[F[_]](using x: In[F[Int]]): List[F[Int]] = Nil
def result[F[_]](using x: In[F[Int]]): F[Int] = null.asInstanceOf[F[Int]]
def plain[F[_]](x: Int): F[Int] = null.asInstanceOf[F[Int]]
class Of[T](val text: String)
object Of:
  given nothing: Of[Nothing] = Of("Nothing")
  given any: Of[Any] = Of("Any")
def typeOf[T](t: => T)(using x: Of[T]): String = x.text

@main def opentyconvars =
  println(ofCo)
  println(ofInv)
  println(ofBinary)
  println(ofNone)
  println(clauses)
  println(params)
  println(binary)
  val ints: List[Option[Int]] = values
  println(ints)
  println(values.size)
  println(typeChecks("typeOf(result)"))
  println(typeChecks("typeOf(plain(1))"))
