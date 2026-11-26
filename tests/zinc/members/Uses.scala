package q

import p.*
import p.Implicits.*
import p.Ops.given
import p.Interp.my

class U extends Greeter:
  def k: Int = Consts.K
  def l: Int = Consts.L
  def s: String = Consts.S
  def color(c: Color): Int = c match
    case Color.Red => 1
    case _ => 2
  def rich: Int = 3.twice
  def described: String = Item().described
  def default: Int = WithDefault().f()
  override def greet: String = super.greet
  val inferred = Factory.make
  def picked = Factory.pick
  def typed(a: Any): Boolean = a match
    case _: Hidden => true
    case _ => false
  def dependent(h: Holder)(x: h.Inner): h.Inner = x
  def bounded[T <: Bound](t: T): T = t
  def interp: String = my"a"
  def loop: Int = (for e <- Seqs.elems yield 1).sum
