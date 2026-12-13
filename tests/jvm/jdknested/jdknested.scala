import java.lang.invoke.VarHandle.{AccessMode, VarHandleDesc}
import java.util.concurrent.TimeUnit
import java.util.function.Supplier

// Nested classes of JDK classes javalib defines under other names.
object jdknested:
  def name(d: Enum.EnumDesc[TimeUnit]): String = d.constantName()

  def handled(d: VarHandleDesc): String = d.varType().displayName()

  def mode(m: AccessMode): String = m.methodName()

  def isDesc(x: Any): Boolean = x match
    case _: Enum.EnumDesc[?] => true
    case _ => false

  def main(args: Array[String]): Unit =
    val desc = TimeUnit.DAYS.describeConstable().get()
    println(name(Enum.EnumDesc.of(desc.constantType(), "DAYS")))
    println(s"${isDesc(desc)} ${isDesc("DAYS")}")
    println(classOf[Enum.EnumDesc[?]])
    println(Array(desc).getClass)
    val supplier: Supplier[Enum.EnumDesc[TimeUnit]] = () => desc
    println(supplier.get().constantName())
    println(handled(VarHandleDesc.ofArray(java.lang.constant.ConstantDescs.CD_int.arrayType())))
    println(mode(AccessMode.GET))
    println(classOf[VarHandleDesc])
