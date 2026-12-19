package scala.scalanative

import scala.scalanative.annotation.alwaysinline
import scala.scalanative.meta.LinktimeInfo.isMultithreadingEnabled
import scala.scalanative.runtime.monitor.BasicMonitor
import scala.scalanative.unsafe.*
import scala.scalanative.unsigned.USize

/** `synchronized` on `null` throws a `NullPointerException`. */
package object runtime {
  private[scalanative] def intrinsic: Nothing = ???
  def getMonitor(obj: _Object): BasicMonitor = ???
  private[runtime] def exitMonitor(obj: _Object): Unit = ???
  def fromRawPtr[T](rawptr: RawPtr): Ptr[T] = ???
  def fromRawSize[T](rawSize: RawSize): Size = ???
  def fromRawUSize[T](rawSize: RawSize): USize = ???
  def toRawSize(size: Size): RawSize = ???
  def toRawSize(size: USize): RawSize = ???

  @alwaysinline
  private[runtime] def enterMonitor(obj: _Object): Unit = {
    if (obj == null) throw new NullPointerException()
    if (isMultithreadingEnabled) getMonitor(obj).enter(obj)
  }
}
