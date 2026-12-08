package sdb.beans

import scala.beans.{BeanProperty, BooleanBeanProperty}

class Bean(@BeanProperty var name: String):
  @BooleanBeanProperty val ready: Boolean = true
  @BeanProperty val size: Int = 1

object Uses:
  def name(b: Bean): String = b.name
