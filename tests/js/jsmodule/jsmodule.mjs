import * as m from "./main.mjs";
import { twice } from "./other.mjs";
console.log(m.hello("node"));
console.log(m.count(3));
console.log(m.version);
console.log(new m.Shape(4).describe());
console.log(twice(21));
