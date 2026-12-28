package java.lang.reflect

import scivolo.Reflection

/** The public static final field `MODULE$` of class `owner`, an object's class, which
 *  `Class.getField` found. The members it does not support refuse.
 */
final class Field(owner: Class[?]) extends AccessibleObject {
  def getName(): String = Reflection.ModuleField

  def getType(): Class[?] = owner

  def getDeclaringClass(): Class[?] = owner

  def getModifiers(): scala.Int = Reflection.ModuleFieldModifiers

  def isSynthetic(): scala.Boolean = false

  def isEnumConstant(): scala.Boolean = false

  override def setAccessible(flag: scala.Boolean): Unit = ()

  /** The object, made on first use; `obj` is ignored, as for any static field. */
  def get(obj: Object): Object = Reflection.moduleOf(owner)

  override def equals(other: Any): scala.Boolean = other match {
    case f: Field => f.getDeclaringClass() == owner
    case _        => false
  }

  override def hashCode(): scala.Int = owner.getName().hashCode() ^ getName().hashCode()

  override def toString(): String =
    Reflection.modifierList(getModifiers()) + owner.getName() + " " + owner.getName() + "." + getName()

  def set(obj: Object, value: Object): Unit = no("set")
  def toGenericString(): String = no("toGenericString")

  private def no(member: String): Nothing = Reflection.unsupported("Field." + member)
}
