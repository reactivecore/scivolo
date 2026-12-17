package java.lang.reflect

import scivolo.Reflection

/** A public method `Class.getMethod` found: method `id` of the VM, named `name`, with parameter
 *  classes `params`. `toString` throws `UnsupportedOperationException` where the VM does not know
 *  the method's JVM modifiers.
 */
final class Method(private val id: scala.Int, name: String, params: scala.Array[Class[?]])
    extends Executable {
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

  def getAnnotatedReturnType(): AnnotatedType = ???
  def getExceptionTypes(): scala.Array[Class[?]] = ???
  def getModifiers(): scala.Int = ???
  def getParameterAnnotations(): scala.Array[scala.Array[java.lang.annotation.Annotation]] = ???
  def getParameterCount(): scala.Int = ???
  def getTypeParameters(): scala.Array[TypeVariable[?]] = ???
  def toGenericString(): String = ???
  private[reflect] def getAnnotationBytes(): scala.Array[scala.Byte] = ???
  private[reflect] def getGenericInfo(): sun.reflect.generics.repository.MethodRepository = ???
  private[reflect] def getSharedExceptionTypes(): scala.Array[Class[?]] = ???
  private[reflect] def getSharedParameterTypes(): scala.Array[Class[?]] = ???
  private[reflect] def handleParameterNumberMismatch(count: scala.Int, types: scala.Array[Class[?]]): scala.Boolean = ???
  private[reflect] def hasGenericInformation(): scala.Boolean = ???
  private[reflect] def specificToGenericStringHeader(sb: java.lang.StringBuilder): Unit = ???
  private[reflect] def specificToStringHeader(sb: java.lang.StringBuilder): Unit = ???

  override def toString(): String = {
    val owner = getDeclaringClass().getName()
    val modifiers = Reflection.modifiers(id)
    if (modifiers < 0) throw new UnsupportedOperationException("Method.toString of " + owner + "." + name)
    Reflection.modifierList(modifiers) + getReturnType().getName() + " " + owner + "." + name +
      Reflection.parameterList(params, ",")
  }
}
