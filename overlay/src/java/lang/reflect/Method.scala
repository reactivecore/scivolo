package java.lang.reflect

import scivolo.Reflection

/** A public method `Class.getMethod` found: method `id` of the VM, named `name`, with parameter
 *  classes `params`. Its parent is `AccessibleObject`, not the JDK's `Executable`.
 */
final class Method(private val id: scala.Int, name: String, params: scala.Array[Class[?]])
    extends AccessibleObject {
  def getName(): String = name

  def getParameterTypes(): scala.Array[Class[?]] = params.clone()

  def getReturnType(): Class[?] = Reflection.returnType(id)

  def getDeclaringClass(): Class[?] = Reflection.declaringClass(id)

  override def setAccessible(flag: scala.Boolean): Unit = ()

  def invoke(obj: Object, args: scala.Array[Object]): Object = Reflection.call(id, params, obj, args)

  override def equals(other: Any): scala.Boolean = other match {
    case m: Method => m.id == id
    case _         => false
  }

  override def hashCode(): scala.Int = getDeclaringClass().getName().hashCode() ^ name.hashCode()

  override def toString(): String = {
    val static = if (Reflection.isStatic(id)) "static " else ""
    val owner = getDeclaringClass().getName()
    "public " + static + getReturnType().getName() + " " + owner + "." + name + Reflection.parameterList(params, ",")
  }
}
