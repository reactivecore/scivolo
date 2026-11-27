package q

import p.*

object Exporter:
  export p.Exports.{exported, ExportedClass}

class UseAlias:
  def a(x: Alias): Unit = ()
  def b: Opaques.Op = Opaques.Op(new Target)
  def c(h: Holder): h.Inner = ???
  def d(x: Bounded): Unit = ()
  def e: Int = Exporter.exported
  def f: Exporter.ExportedClass = ???
