#!/usr/bin/env node
// Извлекает таблицу masTable из исходников paint.net 3.36.7 и печатает её строками Rust.
//
// Использование: node tools/upstream/extract_mas_table.mjs <путь к UserBlendOps.Generated.H.cs>
//
// Таблица нужна тесту crates/paintrust-core/tests/upstream_mas_table.rs: он доказывает,
// что деление через неё совпадает с обычным целочисленным делением. Чтобы не переписывать
// 768 шестнадцатеричных чисел руками, файл читается напрямую из checkout исходников.

import { readFileSync } from "node:fs";

const [source] = process.argv.slice(2);
if (!source) {
  console.error("нужен путь к UserBlendOps.Generated.H.cs");
  process.exit(2);
}

const text = readFileSync(source, "utf8");
// У последней строки (делитель 255) после сдвига нет запятой.
const rows = [
  ...text.matchAll(/0x([0-9A-Fa-f]{8}),\s*0x([0-9A-Fa-f]{8}),\s*(\d+),?\s*\/\/\s*(\d+)/g),
];

if (rows.length !== 256) {
  console.error(`ожидалось 256 строк таблицы, найдено ${rows.length}`);
  process.exit(1);
}

rows.forEach(([, m, a, s, index], position) => {
  if (Number(index) !== position) {
    console.error(`строка ${position} подписана как делитель ${index}`);
    process.exit(1);
  }
  console.log(`    [0x${m}, 0x${a}, ${s}], // ${index}`);
});
