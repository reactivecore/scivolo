package scala.probe

import scala.annotation.unchecked.uncheckedVariance as uV

final class Converter[+T](items: List[T]) {
  def to[Col[_]](factory: scala.collection.Factory[T, Col[T @uV]]): Col[T @uV] = items.to(factory)
  def toAgain[Col[_]](factory: scala.collection.Factory[T, Col[T @uV]]): Col[T @uV] = items.to(factory)
}

final class Entries[K, +V](val toMap: Map[K, V]) extends AnyVal {
  def to[Col[_]](factory: scala.collection.Factory[(K, V), Col[(K, V) @uV]]): Col[(K, V) @uV] =
    toMap.to(factory)
}
