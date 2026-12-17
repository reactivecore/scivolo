package java.lang.reflect

import scivolo.Reflection

/** A public method `Class.getMethod` found: method `id` of the VM, named `name`, with parameter
 *  classes `params`. `toString` and `getModifiers` throw `UnsatisfiedLinkError` where the VM does
 *  not know the method's JVM modifiers, as do the members it does not support.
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

  def getParameterCount(): scala.Int = params.length

  def getModifiers(): scala.Int = Reflection.modifiers(id) match {
    case -1 => no("getModifiers")
    case m  => m & ~Reflection.DefaultMethod
  }

  def getAnnotatedReturnType(): AnnotatedType = no("getAnnotatedReturnType")
  def getExceptionTypes(): scala.Array[Class[?]] = no("getExceptionTypes")
  def getParameterAnnotations(): scala.Array[scala.Array[java.lang.annotation.Annotation]] = no("getParameterAnnotations")
  def getTypeParameters(): scala.Array[TypeVariable[?]] = no("getTypeParameters")
  def toGenericString(): String = no("toGenericString")
  private[reflect] def getAnnotationBytes(): scala.Array[scala.Byte] = no("getAnnotationBytes")
  private[reflect] def getGenericInfo(): sun.reflect.generics.repository.MethodRepository = no("getGenericInfo")
  private[reflect] def getSharedExceptionTypes(): scala.Array[Class[?]] = no("getSharedExceptionTypes")
  private[reflect] def getSharedParameterTypes(): scala.Array[Class[?]] = no("getSharedParameterTypes")
  private[reflect] def handleParameterNumberMismatch(n: scala.Int, ps: scala.Array[Class[?]]): scala.Boolean = no("handleParameterNumberMismatch")
  private[reflect] def hasGenericInformation(): scala.Boolean = no("hasGenericInformation")
  private[reflect] def specificToGenericStringHeader(sb: java.lang.StringBuilder): Unit = no("specificToGenericStringHeader")
  private[reflect] def specificToStringHeader(sb: java.lang.StringBuilder): Unit = no("specificToStringHeader")

  private def no(member: String): Nothing = Reflection.unsupported("Method." + member)

  override def toString(): String = {
    val owner = getDeclaringClass().getName()
    val modifiers = Reflection.modifiers(id)
    if (modifiers < 0) no("toString of " + owner + "." + name)
    Reflection.modifierList(modifiers) + getReturnType().getName() + " " + owner + "." + name +
      Reflection.parameterList(params, ",")
  }
}
