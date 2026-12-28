package scivolo

import java.lang.reflect.{Field, InvocationTargetException, Method}

/** Java reflection on the VM's classes, `Class.getMethod`, `Method.invoke` and `Class.getField`: a
 *  method is the number the VM gives it. Outside the VM its natives throw `UnsatisfiedLinkError`.
 */
object Reflection {

  /** The public method `name` of class `cls` with parameter classes `params`, inherited ones too,
   *  as `Class.getMethod` finds it: `-1` if there is none.
   */
  def find(cls: Class[?], name: String, params: Array[Class[?]]): Int = throw new UnsatisfiedLinkError("VM native")

  def returnType(method: Int): Class[?] = throw new UnsatisfiedLinkError("VM native")

  def declaringClass(method: Int): Class[?] = throw new UnsatisfiedLinkError("VM native")

  def isStatic(method: Int): Boolean = throw new UnsatisfiedLinkError("VM native")

  /** The JVM modifiers of `method`, with bit `0x10000` for a trait's method with a body; `-1`
   *  where the VM does not know them.
   */
  def modifiers(method: Int): Int = throw new UnsatisfiedLinkError("VM native")

  /** The bit of `modifiers` for a trait's method with a body. */
  final val DefaultMethod = 0x10000

  /** The prefix of the message of the `InternalError` the VM throws for a feature it does not
   *  support (`natives::UNSUPPORTED`).
   */
  private final val Unsupported = "scivolo: unsupported: "

  /** Throws the VM's `InternalError` for `member` it does not support. */
  def unsupported(member: String): Nothing = throw new InternalError(Unsupported + member)

  /** Determines whether `t` is the VM's `InternalError` for a feature it does not support. */
  private def isRefusal(t: Throwable): Boolean =
    t.isInstanceOf[InternalError] && t.getMessage != null && t.getMessage.startsWith(Unsupported)

  /** The bits of the words `Method.toString` prints, in its order. */
  private val ModifierBits = Array(0x1, 0x400, 0x8, 0x10, DefaultMethod)

  /** The words of `ModifierBits`. */
  private val ModifierWords = Array("public", "abstract", "static", "final", "default")

  /** The words `Method.toString` prints for `modifiers`, each followed by a space. */
  def modifierList(modifiers: Int): String = {
    val b = new java.lang.StringBuilder
    var i = 0
    while (i < ModifierBits.length) {
      if ((modifiers & ModifierBits(i)) != 0) b.append(ModifierWords(i)).append(' ')
      i += 1
    }
    b.toString
  }

  /** Calls `method` on `obj` with `args` of its parameter types, boxed: its result boxed, `null`
   *  for `Unit`.
   */
  def invoke(method: Int, obj: Object, args: Array[Object]): Object = throw new UnsatisfiedLinkError("VM native")

  /** Finds the public method `name` of `cls` with parameter classes `parameterTypes`
   *  (`Class.getMethod`), else throws `NoSuchMethodException`.
   */
  def method(cls: Class[?], name: String, parameterTypes: Array[Class[?]]): Method = {
    if (name == null) throw new NullPointerException()
    val params = if (parameterTypes == null) new Array[Class[?]](0) else parameterTypes.clone()
    val id = if (cls.isArray()) find(classOf[Object], name, params) else find(cls, name, params)
    val objectProtected = (name == "clone" || name == "finalize") && params.length == 0 &&
      id != -1 && declaringClass(id) == classOf[Object]
    if (id == -1 || objectProtected) throw new NoSuchMethodException(cls.getName() + "." + name + parameterList(params, ","))
    new Method(id, name, params)
  }

  /** The name of the field that holds the instance of an object. */
  final val ModuleField = "MODULE$"

  /** The JVM modifiers of `ModuleField`: public static final. */
  final val ModuleFieldModifiers = 0x19

  /** Whether class `cls`, no array or primitive class, has a public field `name`: `0` for no, `1`
   *  for the `ModuleField` of an object, `-1` where the VM does not know.
   */
  def fieldKind(cls: Class[?], name: String): Int = throw new UnsatisfiedLinkError("VM native")

  /** The instance of the object of class `cls`, made on first use. */
  def moduleOf(cls: Class[?]): Object = throw new UnsatisfiedLinkError("VM native")

  /** Finds the public field `name` of `cls` (`Class.getField`), else throws
   *  `NoSuchFieldException`; refuses a field that Java's part of `cls` may have.
   */
  def field(cls: Class[?], name: String): Field = {
    if (name == null) throw new NullPointerException()
    val kind = if (cls.isArray() || cls.isPrimitive()) 0 else fieldKind(cls, name)
    kind match {
      case 1 => new Field(cls)
      case 0 => throw new NoSuchFieldException(name)
      case _ => unsupported("Class.getField of " + cls.getName() + "." + name)
    }
  }

  /** The names of `classes` in parentheses, separated by `separator`. */
  def parameterList(classes: Array[Class[?]], separator: String): String = {
    val b = new java.lang.StringBuilder("(")
    var i = 0
    while (i < classes.length) {
      if (i > 0) b.append(separator)
      b.append(if (classes(i) == null) "null" else classes(i).getName())
      i += 1
    }
    b.append(")").toString
  }

  /** Calls method `id` with parameter classes `params` on `obj` with `args`, after the checks of
   *  `Method.invoke`; an exception the method throws is wrapped in `InvocationTargetException`,
   *  but for the VM's refusal of a feature it does not support.
   */
  def call(id: Int, params: Array[Class[?]], obj: Object, args: Array[Object]): Object = {
    if (!isStatic(id)) {
      if (obj == null) throw new NullPointerException()
      if (!declaringClass(id).isInstance(obj))
        throw new IllegalArgumentException("object is not an instance of declaring class")
    }
    val actual = if (args == null) new Array[Object](0) else args
    if (actual.length != params.length)
      throw new IllegalArgumentException("wrong number of arguments: " + actual.length + " expected: " + params.length)
    val checked = new Array[Object](actual.length)
    var i = 0
    while (i < actual.length) {
      checked(i) = argument(params(i), actual(i))
      i += 1
    }
    try invoke(id, obj, checked)
    catch { case t: Throwable => throw (if (isRefusal(t)) t else new InvocationTargetException(t)) }
  }

  private def mismatch: Nothing = throw new IllegalArgumentException("argument type mismatch")

  /** Argument `a` for a parameter of class `p`: a box of `p`'s type, widened as the JVM widens
   *  primitive arguments, for a primitive class.
   */
  private def argument(p: Class[?], a: Object): Object =
    if (!p.isPrimitive()) { if (a == null || p.isInstance(a)) a else mismatch }
    else if (a == null) mismatch
    else if (p == java.lang.Boolean.TYPE) { if (a.isInstanceOf[java.lang.Boolean]) a else mismatch }
    else if (p == java.lang.Character.TYPE) { if (a.isInstanceOf[java.lang.Character]) a else mismatch }
    else {
      val to = numericRank(p)
      val (from, n) = a match {
        case c: java.lang.Character => (CharRank, java.lang.Integer.valueOf(c.charValue().toInt): java.lang.Number)
        case n: java.lang.Byte => (0, n)
        case n: java.lang.Short => (1, n)
        case n: java.lang.Integer => (2, n)
        case n: java.lang.Long => (3, n)
        case n: java.lang.Float => (4, n)
        case n: java.lang.Double => (5, n)
        case _ => mismatch
      }
      if (to < 0 || from > to) mismatch
      to match {
        case 0 => n
        case 1 => java.lang.Short.valueOf(n.shortValue())
        case 2 => java.lang.Integer.valueOf(n.intValue())
        case 3 => java.lang.Long.valueOf(n.longValue())
        case 4 => java.lang.Float.valueOf(n.floatValue())
        case _ => java.lang.Double.valueOf(n.doubleValue())
      }
    }

  /** The rank of a `char` argument: it widens to `int` and wider only. */
  private final val CharRank = 2

  /** The rank of numeric primitive class `p` in the JVM's widening order, `-1` for another. */
  private def numericRank(p: Class[?]): Int =
    if (p == java.lang.Byte.TYPE) 0
    else if (p == java.lang.Short.TYPE) 1
    else if (p == java.lang.Integer.TYPE) 2
    else if (p == java.lang.Long.TYPE) 3
    else if (p == java.lang.Float.TYPE) 4
    else if (p == java.lang.Double.TYPE) 5
    else -1
}
