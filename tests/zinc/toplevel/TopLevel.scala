package q

import p.Dep

def top: Dep = Dep()

val alsoTop: p.Outer.Deep.Deeper = p.Outer.Deep.Deeper()

extension (d: Dep) def ext: Int = 1
