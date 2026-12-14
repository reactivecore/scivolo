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

object Main:
  def abstractly(b: Bus)(c: b.Classifier): Boolean = b.subscribe(c)
  def intersected(b: Bus & Managed & ActorClassifier): Boolean = b.subscribe("i")
  def nested(b: Bus & (Managed & ActorClassifier)): Boolean = b.subscribe("n")
  def reordered(b: ActorClassifier & Managed & Bus): Boolean = b.subscribe("r")
  def main(args: Array[String]): Unit =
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
