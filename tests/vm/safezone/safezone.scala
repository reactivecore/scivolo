// The published nativelib (Scala 3.3) lacks Scala Native 0.5.13's `scala-3.9+` SafeZoneAllocator;
// this one has its `allocate` and zone natives.
package scala.scalanative

import scala.scalanative.memory.SafeZone
import scala.scalanative.unsafe.{define, extern, name}

package runtime {
  object SafeZoneAllocator {
    def allocate[T](sz: SafeZone, obj: T): T = intrinsic
  }

  @extern @define("__SCALANATIVE_MEMORY_SAFEZONE") object Zones {
    @name("scalanative_zone_open") def open(): RawPtr = extern
    @name("scalanative_zone_alloc") def alloc(zone: RawPtr, cls: RawPtr, size: RawSize): RawPtr = extern
    @name("scalanative_zone_close") def close(zone: RawPtr): Unit = extern
  }
}

class CountingZone extends SafeZone {
  import runtime.{RawPtr, RawSize}
  val handle: RawPtr = runtime.Zones.open()
  var allocations = 0
  var open = true
  override def allocImpl(cls: RawPtr, size: RawSize): RawPtr = {
    if (!open) throw new IllegalStateException("closed")
    allocations += 1
    runtime.Zones.alloc(handle, cls, size)
  }
  def close(): Unit = {
    open = false
    runtime.Zones.close(handle)
  }
}

case class Point(x: Int, y: Int)
case class Box(p: Point)

object safezone {
  import runtime.SafeZoneAllocator.allocate

  def main(args: Array[String]): Unit = {
    val zone = new CountingZone
    val heap = Point(1, 2)
    val p = allocate(zone, new Point(3, 4))
    val b = allocate(zone, new Box(heap))
    val ints = allocate(zone, new Array[Int](3))
    val points = allocate(zone, new Array[Point](2))
    ints(2) = 7
    points(1) = p
    println(s"$p ${b.p} ${ints.toList} ${points.toList}")
    println(zone.allocations)
    zone.close()
    try allocate(zone, new Point(5, 6))
    catch { case e: IllegalStateException => println(e.getMessage) }
  }
}
