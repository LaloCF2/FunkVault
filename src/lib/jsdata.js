// Lee archivos como `window.MOD_DATA = { ... };` sin ejecutarlos (no usamos eval).
// Entiende objetos, listas, textos ('', "", ``), números, true/false/null,
// comentarios y comas de más.

export function parseJsData(source) {
  const start = source.indexOf("{", source.indexOf("="));
  if (start < 0) throw new Error("No encontré los datos");
  const p = new Parser(source, start);
  return p.value();
}

class Parser {
  constructor(s, i) {
    this.s = s;
    this.i = i;
  }

  fail(msg) {
    const line = this.s.slice(0, this.i).split("\n").length;
    throw new Error(`${msg} (línea ${line})`);
  }

  skip() {
    const s = this.s;
    for (;;) {
      const c = s[this.i];
      if (c === " " || c === "\n" || c === "\r" || c === "\t" || c === "﻿") this.i++;
      else if (c === "/" && s[this.i + 1] === "/") {
        const e = s.indexOf("\n", this.i);
        this.i = e < 0 ? s.length : e + 1;
      } else if (c === "/" && s[this.i + 1] === "*") {
        const e = s.indexOf("*/", this.i + 2);
        this.i = e < 0 ? s.length : e + 2;
      } else return;
    }
  }

  value() {
    this.skip();
    const c = this.s[this.i];
    if (c === "{") return this.object();
    if (c === "[") return this.array();
    if (c === '"' || c === "'" || c === "`") return this.string();
    if (c === "-" || c === "." || (c >= "0" && c <= "9")) return this.number();
    const word = this.ident();
    if (word === "true") return true;
    if (word === "false") return false;
    if (word === "null" || word === "undefined") return null;
    this.fail(`Valor inesperado «${word || c}»`);
  }

  ident() {
    const m = /^[A-Za-z_$][\w$]*/.exec(this.s.slice(this.i, this.i + 200));
    if (!m) return "";
    this.i += m[0].length;
    return m[0];
  }

  number() {
    const m = /^-?(?:0x[0-9a-f]+|\d*\.?\d+(?:e[+-]?\d+)?)/i.exec(this.s.slice(this.i, this.i + 60));
    if (!m) this.fail("Número inválido");
    this.i += m[0].length;
    return Number(m[0]);
  }

  string() {
    const q = this.s[this.i++];
    let out = "";
    const s = this.s;
    while (this.i < s.length) {
      const c = s[this.i++];
      if (c === q) return out;
      if (c === "\\") {
        const n = s[this.i++];
        if (n === "n") out += "\n";
        else if (n === "t") out += "\t";
        else if (n === "r") out += "";
        else if (n === "u") {
          out += String.fromCharCode(parseInt(s.slice(this.i, this.i + 4), 16));
          this.i += 4;
        } else if (n === "\n") out += "";
        else out += n;
      } else out += c;
    }
    this.fail("Texto sin cerrar");
  }

  object() {
    this.i++;
    const obj = {};
    for (;;) {
      this.skip();
      if (this.s[this.i] === "}") {
        this.i++;
        return obj;
      }
      const c = this.s[this.i];
      const key = c === '"' || c === "'" ? this.string() : c >= "0" && c <= "9" ? String(this.number()) : this.ident();
      if (!key) this.fail("Clave inválida");
      this.skip();
      if (this.s[this.i] !== ":") this.fail("Falta «:»");
      this.i++;
      obj[key] = this.value();
      this.skip();
      if (this.s[this.i] === ",") this.i++;
      else if (this.s[this.i] !== "}") this.fail("Falta «,» o «}»");
    }
  }

  array() {
    this.i++;
    const arr = [];
    for (;;) {
      this.skip();
      if (this.s[this.i] === "]") {
        this.i++;
        return arr;
      }
      arr.push(this.value());
      this.skip();
      if (this.s[this.i] === ",") this.i++;
      else if (this.s[this.i] !== "]") this.fail("Falta «,» o «]»");
    }
  }
}
