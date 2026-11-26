const path = require("path");
globalThis.fallbacks = {
  path: path,
  basename: path.basename,
  Emitter: require("events").EventEmitter,
};
require("./main.js");
