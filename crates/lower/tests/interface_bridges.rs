//! A trait's method gets an interface bridge to an abstract member of its parent traits whose
//! erased type it conforms to, also where only one of them takes type parameters, as
//! `BitSetOps.map` does to `IterableOnceOps.map`.

mod snippet;

use snippet::lowered;

#[test]
fn monomorphic_method_bridges_polymorphic_member() {
    let source = "trait OnceOps[+CC[_]] { def map[B](f: Int => B): CC[B] }
trait IterOps[+CC[_]] extends OnceOps[CC] { def map[B](f: Int => B): CC[B] = ??? }
trait Ops[+C <: Ops[C]] extends IterOps[List] { def map(f: Int => Int): C = ??? }";
    let Some(ops) = lowered(source, "Ops") else { return };
    let bridge = "def @Ops::map(scala.Function1): java.lang.Object";
    assert!(ops.contains(bridge), "a bridge to the polymorphic member: {ops}");
}
