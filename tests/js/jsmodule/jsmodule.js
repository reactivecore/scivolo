const m = require("./main.js");
console.log(m.hello("node"));
console.log(m.count(3));
console.log(m.version);
console.log(new m.Shape(4).describe());
console.log(require("./other.js").twice(21));
