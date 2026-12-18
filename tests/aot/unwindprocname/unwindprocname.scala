import scala.scalanative.unsafe.*
import scala.scalanative.unsigned.*

object unwindprocname {
  def main(args: Array[String]): Unit = {
    val context = stackalloc[Byte](unwind.sizeOfContext)
    val cursor = stackalloc[Byte](unwind.sizeOfCursor)
    unwind.get_context(context)
    unwind.init_local(cursor, context)
    val buffer = stackalloc[Byte](256)
    val offset = stackalloc[Long]()
    val found = unwind.get_proc_name(cursor, buffer, 256.toUSize, offset)
    println(found == 0 || found == -1)
  }
}

@extern object unwind {
  @name("scalanative_unwind_get_context")
  def get_context(context: Ptr[Byte]): CInt = extern
  @name("scalanative_unwind_init_local")
  def init_local(cursor: Ptr[Byte], context: Ptr[Byte]): CInt = extern
  @name("scalanative_unwind_get_proc_name")
  def get_proc_name(cursor: Ptr[Byte], buffer: CString, length: CSize, offset: Ptr[Long]): CInt = extern
  @name("scalanative_unwind_sizeof_context")
  def sizeOfContext: Int = extern
  @name("scalanative_unwind_sizeof_cursor")
  def sizeOfCursor: Int = extern
}
