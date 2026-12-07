#!/usr/bin/env node
// Печатает класс одного режима наложения из UserBlendOps.Generated.cs в читаемом виде:
// метод или блок на своей строке. Диагностический помощник для extract_blend_ops.mjs.
//
// Использование: node tools/upstream/show_blend_op.mjs <Generated.cs> <ИмяРежима>

import { readFileSync } from "node:fs";

const [source, name] = process.argv.slice(2);
if (!source || !name) {
  console.error("нужны путь к UserBlendOps.Generated.cs и имя режима, например Multiply");
  process.exit(2);
}

const lines = readFileSync(source, "utf8").split(/\r?\n/);
const start = lines.findIndex((line) => line.includes(`sealed class ${name}BlendOp :`));
if (start < 0) {
  console.error(`класс ${name}BlendOp не найден`);
  process.exit(1);
}

const text = lines.slice(start, start + 2).join("\n");
process.stdout.write(text.replaceAll(/; (?=(?:int|uint|if|else|while|return|\{))/g, ";\n") + "\n");
