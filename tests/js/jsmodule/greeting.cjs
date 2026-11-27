exports.greet = (name) => "hello " + name;
exports.punctuation = "!";
exports.Counter = class Counter {
  constructor(start) {
    this.n = start;
  }
  next() {
    this.n += 1;
    return this.n;
  }
};
