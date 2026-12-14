trait Bus:
  type Event
  type Classifier
  def subscribe(to: Classifier): Boolean
  def publish(e: Event): String
  def both(e: Event, c: Classifier): List[Classifier]

trait ActorClassifier { this: Bus =>
  type Classifier = String
}

trait EventIs { this: Bus =>
  type Event = Int
}

trait Managed { this: Bus & ActorClassifier =>
  def subscribe(to: Classifier): Boolean = { println(to); true }
}

trait Publishing { this: Bus & ActorClassifier & EventIs =>
  def publish(e: Event): String = s"event ${e + 1}"
  def both(e: Event, c: Classifier): List[Classifier] = List.fill(e)(c)
}

class Full extends Bus with Managed with ActorClassifier with EventIs with Publishing

class Named { def name: String = "member" }
object Named:
  implicit class Ops(n: Named) { def name: String = "view" }
trait NamedClassifier { this: Bus => type Classifier = Named }
trait Returning { this: Bus & NamedClassifier => def same(c: Classifier): Classifier = c }
abstract class Aliased extends Bus with NamedClassifier with Returning

object Main:
  def abstractly(b: Bus)(c: b.Classifier): Boolean = b.subscribe(c)
  def intersected(b: Bus & Managed & ActorClassifier): Boolean = b.subscribe("i")
  def nested(b: Bus & (Managed & ActorClassifier)): Boolean = b.subscribe("n")
  def reordered(b: ActorClassifier & Managed & Bus): Boolean = b.subscribe("r")
  def aliased(b: Aliased): String =
    val c: b.Classifier = new Named
    c.name + " " + b.same(c).name
  def main(args: Array[String]): Unit =
    println(aliased(new Aliased {
      def subscribe(to: Classifier): Boolean = true
      def publish(e: Event): String = ""
      def both(e: Event, c: Classifier): List[Classifier] = Nil
    }))
    println((new Full).both(1, "a.b").head.split("\\.").length)
    val bus = new Bus with Managed with ActorClassifier with EventIs with Publishing {}
    println(bus.subscribe("a"))
    println(bus.publish(2))
    println(bus.both(2, "x"))
    val full = new Full
    println(full.subscribe("b"))
    println(full.both(1, "y").head.length)
    println(abstractly(full)("c"))
    println(intersected(bus))
    println(nested(bus))
    println(reordered(bus))
