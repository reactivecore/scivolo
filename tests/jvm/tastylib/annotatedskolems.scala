class Arg
class one(x: Any) extends scala.annotation.StaticAnnotation

// Inferred types whose annotation names a parameter applied to an argument that is no path.
object AnnotatedSkolems {
  def arg(): Arg = new Arg
  def plain(x: Arg): String @one(x) = "p"
  def array(x: Arg): Array[String @one(x)] = Array("a")
  def list(x: Arg): List[String @one(x)] = List("l")
  val function: (x: Arg) => Array[String @one(x)] = x => Array("f")
  val a = plain(arg())
  val b = array(arg())
  val c = list(arg())
  val d = function(arg())
  def e = array(new Arg)
  var f = plain(new Arg)
}
