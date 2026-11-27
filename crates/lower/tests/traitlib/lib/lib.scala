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

trait Cell(var c: Int):
  def bump(): Int = { c += 1; c }

trait Logged(val tag: String):
  lazy val lz: String = { println("lz " + tag); tag * 2 }
  val w: Int = { println("w " + tag); tag.length }

trait Twice extends Logged

abstract class Instance[T]:
  abstract class TreeTraverser:
    def traverse(t: T): Unit

object tpd extends Instance[Int]

trait Collector(rec: String) extends tpd.TreeTraverser:
  def name: String = rec

trait Input:
  var value: String
