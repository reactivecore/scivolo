const fs = require("fs");
const path = require("path");
const vm = require("vm");
vm.runInThisContext(fs.readFileSync(path.join(__dirname, "main.js"), "utf8"));
vm.runInThisContext("console.log(greet('script')); console.log(answer);");
