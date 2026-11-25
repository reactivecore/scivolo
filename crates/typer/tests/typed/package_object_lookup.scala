package object r:
  def fromObj = "fromObj"
  def both = "obj-both"
  private def secret = 1
  def useSecret = secret
  type A = Int
  implicit val ri: Int = 42
  def cls = getClass
  def same = equals(this)

package r:
  trait Helpers:
    def helper = "helper"

  package object q extends Helpers:
    opaque type O = Int
    def mk(i: Int): O = i
    def inc(o: O): O = o + 1
    def useQ = helper + hashCode

  def useObj = fromObj + both + useSecret
  def a: A = 7
  def needs(using i: Int) = i
  def hash = hashCode
  def test = isInstanceOf[Predef.type]
  class K:
    def both = "K-both"
    def callBoth = both + "/" + useObj + getClass
