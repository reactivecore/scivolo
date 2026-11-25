def cls = getClass.getName
def hash = hashCode == Predef.hashCode
def hashHash = ## == Predef.##
def str = toString.takeWhile(_ != '@')
def same = equals(Predef)
def ref = eq(Predef)
def notRef = ne(Predef)
def explicitRef = Predef.eq(Predef)
def test = isInstanceOf[Predef.type]
def own = this.getClass.getName

class Inner:
  def cls = getClass.getName

package object o:
  import scala.util.Random.*
  def cls = getClass.getName
  def hash = hashCode == scala.util.Random.hashCode

package object shown:
  override def toString = "shown"
  def str = toString

@main def bareuniversals =
  println(cls)
  println(hash)
  println(hashHash)
  println(str)
  println(same)
  println(ref)
  println(notRef)
  println(explicitRef)
  println(test)
  println(own)
  println(Inner().cls)
  println(o.cls)
  println(o.hash)
  println(shown.str)
