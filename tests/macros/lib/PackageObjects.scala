package macrolib

/** An inline implicit a package object inherits, whose body refers to its trait's `this`. */
trait Naming:
  def named(s: String): String = "named " + s

  inline implicit def maker: Maker = new Maker:
    def make(): String = named("x")

trait Maker:
  def make(): String

package object pkgauto extends Naming
