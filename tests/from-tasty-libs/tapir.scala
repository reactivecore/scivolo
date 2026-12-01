import sttp.tapir.*
import sttp.tapir.generic.auto.*

final case class Address(city: String, zip: Option[String])
final case class Person(name: String, age: Int, addresses: List[Address])

object TapirMain:
  def main(args: Array[String]): Unit =
    val schema = summon[Schema[Person]]
    println(schema.name)
    schema.schemaType match
      case p: SchemaType.SProduct[?] => println(p.fields.map(_.name.name))
      case other => println(other)
