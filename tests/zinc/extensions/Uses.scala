package q

import scala.language.implicitConversions
import p.*
import p.Conv.given
import p.Ctxs.given

class U:
  def a = Box(1).doubled
  def b = topLevel(topVal)
  def c = summon[Show[Box]].show(Box(1))
  def d: Converted = 3
  def e(using c: Ctx): Int = 1
  def f = e
