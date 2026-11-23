trait Idiom:
  def show: String

trait Helpers(val a: Int, val b: String) extends Idiom:
  val z: Long = a * 10000000000L

trait Skel extends Helpers:
  def skel: String = "skel " + show

trait Body(val p: Long) extends Skel

trait Sync extends Body

trait Boxed[A](val item: A, hidden: Int):
  def twice: Int = hidden * 2

trait Curried(val x: Int)(val y: Int):
  def sum: Int = x + y

abstract class Instance[T]:
  abstract class TreeTraverser:
    def traverse(t: T): Unit

object tpd extends Instance[Int]

trait Collector(rec: String) extends tpd.TreeTraverser:
  def name: String = rec
