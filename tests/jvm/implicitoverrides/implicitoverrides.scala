// An implicit member beside a member of the same name that is not implicit, in another parent: the
// member the class has decides whether it is an implicit candidate, as Pekko's `self` in `Stash`.
class Ref(val name: String):
  def !(message: Any)(implicit sender: Ref = null): String =
    s"$message from ${if sender == null then "nobody" else sender.name}"

trait Actor:
  implicit final val self: Ref = new Ref("self")

trait StashSupport:
  def self: Ref
  def stash: Int = 1

trait Plain:
  def self: Ref = new Ref("plain")

trait Implicit extends Plain:
  override implicit def self: Ref = new Ref("implicit")

trait Hidden extends Implicit:
  override def self: Ref = new Ref("hidden")

trait Stash extends Actor with StashSupport
trait StashFirst extends StashSupport with Actor

class WithStash(to: Ref) extends Actor with Stash:
  def send: String = to ! 1
  class Inner:
    def send: String = to ! 2
  def nested: () => String = () => new Inner().send

class First(to: Ref) extends StashFirst:
  def send: String = to ! 3

class Direct(to: Ref) extends StashSupport with Actor:
  def send: String = to ! 4

class Overriding(to: Ref) extends Plain with Implicit:
  def send: String = to ! 5

class Overridden(to: Ref) extends Hidden:
  def send: String = to ! 6

abstract class SelfTyped(to: Ref) extends StashSupport:
  this: Actor =>
  def send: String = to ! 7

// The self type overrides the class's own concrete member, without `implicit` or with it.
trait SelfHides(to: Ref) extends Implicit:
  this: Hidden =>
  def send: String = to ! 9

trait SelfGives(to: Ref) extends Plain:
  this: Implicit =>
  def send: String = to ! 10
  class Inner:
    def send: String = to ! 11

trait OwnHidden:
  this: OwnHiding =>
  implicit def self: Ref = new Ref("own")
  def send: String = new Ref("to") ! 12

trait OwnHiding extends OwnHidden:
  override def self: Ref = new Ref("hiding")

trait OwnConcrete:
  this: Actor2 =>
  def self: Ref = new Ref("concrete")
  def send: String = new Ref("to") ! 13

trait Actor2:
  implicit def self: Ref

class Imported(to: Ref):
  val stash = new WithStash(to)
  import stash.*
  def send: String = to ! 8

object Main:
  def main(args: Array[String]): Unit =
    val to = new Ref("to")
    println(new WithStash(to).send)
    println(new WithStash(to).nested())
    println(new First(to).send)
    println(new Direct(to).send)
    println(new Overriding(to).send)
    println(new Overridden(to).send)
    println((new SelfTyped(to) with Actor).send)
    println(new Imported(to).send)
    println((new SelfHides(to) with Hidden {}).send)
    val gives = new SelfGives(to) with Implicit {}
    println(gives.send)
    println(new gives.Inner().send)
    println((new OwnHiding {}).send)
    println((new OwnConcrete with Actor2 {}).send)
