import java.text.{AttributedCharacterIterator, AttributedString, CharacterIterator}
import java.util.{EnumMap, EventListenerProxy}

trait Named:
  def name: String

class Person(val name: String) extends Named

class Bounded[T <: Named](val value: T, val values: Array[T])
class Dependent[S <: Named, T <: S](val value: T)
class Covariant[+T <: Named](val value: T)
class Recursive[T <: Comparable[T]](val value: T)
class Unbounded[T](val values: Array[T])

// Members typed by a type parameter selected on a value whose type gives it a wildcard erase to
// the parameter's bounds; `clone` of an interface hides `Object.clone`.
object wildcardmembers:
  def listener(x: EventListenerProxy[?]) = x.getListener()
  def key(x: EnumMap[?, ?]) = x.keySet().iterator().next()
  def value(x: Bounded[?]) = x.value
  def values(x: Bounded[?]) = x.values
  def dependent(x: Dependent[?, ?]) = x.value
  def covariant(x: Covariant[?]) = x.value
  def recursive(x: Recursive[?]) = x.value
  def unbounded(x: Unbounded[?]) = x.values
  def wildcardBound(x: Unbounded[? <: Named]) = x.values
  def narrowed(x: Bounded[? <: Person]) = x.value

  def number: Class[? <: Number] = classOf[Number]
  def subclass(x: Class[?]) = x.asSubclass(number)

  def copy(x: AttributedCharacterIterator) = x.clone()
  def copied(x: CharacterIterator) = x.clone()

  def main(args: Array[String]): Unit =
    val methods = getClass.getDeclaredMethods.filter(m => m.getParameterCount == 1 && !m.getName.contains("$"))
    methods.map(m => s"${m.getName}: ${m.getReturnType.getSimpleName}").sorted.filter(!_.startsWith("main")).foreach(println)

    val person = Person("p")
    val bounded = Bounded(person, Array(person))
    println(value(bounded).name + values(bounded)(0).name + dependent(Dependent[Person, Person](person)).name)
    println(covariant(Covariant(person)).name + wildcardBound(Unbounded(Array(person)))(0).name)
    val iterator = AttributedString("abc").getIterator()
    println(copy(iterator) == iterator)
    println(copied(iterator) == iterator)
    val number: Class[? <: Number] = subclass(classOf[Integer])
    println(number)
