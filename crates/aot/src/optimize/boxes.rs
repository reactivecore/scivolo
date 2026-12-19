//! The methods that box and unbox primitives.

use nir::GlobalId;
use rustc_hash::FxHashMap;
use vm::World;

/// What a boxing method does with values of a box class.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BoxMethod {
    Box(GlobalId),
    Unbox(GlobalId),
}

/// Each box class with the mangled type of its primitive and the method that gives its value.
const CLASSES: [(&str, &str, &str); 8] = [
    ("java.lang.Boolean", "z", "booleanValue"),
    ("java.lang.Character", "c", "charValue"),
    ("java.lang.Byte", "b", "byteValue"),
    ("java.lang.Short", "s", "shortValue"),
    ("java.lang.Integer", "i", "intValue"),
    ("java.lang.Long", "j", "longValue"),
    ("java.lang.Float", "f", "floatValue"),
    ("java.lang.Double", "d", "doubleValue"),
];

/// Names the methods of `BoxesRunTime` that box and unbox, with `Integer.valueOf`,
/// `Integer.intValue` and those of the other box classes.
pub fn methods(world: &mut World) -> FxHashMap<GlobalId, BoxMethod> {
    let mut methods = FxHashMap::default();
    for (class, primitive, value) in CLASSES {
        let name = world.top(class);
        for (boxing, method) in [(true, BoxMethod::Box(name)), (false, BoxMethod::Unbox(name))] {
            let Some((owner, sig)) = vm::box_method(class, boxing) else { continue };
            let owner = world.top(owner);
            methods.insert(world.member(owner, &sig), method);
        }
        let companion = world.top(&format!("{class}$"));
        let value_of = format!("D7valueOf{primitive}L{}{class}EO", class.len());
        methods.insert(world.member(companion, &value_of), BoxMethod::Box(name));
        let value = format!("D{}{value}{primitive}EO", value.len());
        methods.insert(world.member(name, &value), BoxMethod::Unbox(name));
    }
    methods
}
