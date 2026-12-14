package lib

import scala.compiletime.*

trait Codec[T]:
  def name: String

inline def shape[T]: String = inline erasedValue[T] match
  case _: Double       => "double"
  case _: Units.Meters => "meters"

object Units:
  opaque type Meters = Double
  inline def direct: String = shape[Meters]
  object Meters:
    inline def nested: String = shape[Meters]
    inline given Codec[Meters] = new Codec[Meters] { def name = shape[Meters] }
    object Deep:
      opaque type Feet = Int
      inline def both: String = inline erasedValue[Meters] match
        case _: Double => inline erasedValue[Feet] match { case _: Int => "double, int" }

inline def codecName[T]: String = summonInline[Codec[T]].name
