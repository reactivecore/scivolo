package jn

class UsesMaker:
  def size = new Maker().item().size
  def depth = new Maker().in().depth
  def named(m: Maker) = m.named(m.item())

class Extends extends Maker
