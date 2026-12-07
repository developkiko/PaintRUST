#!/usr/bin/env node
// Готовит C#-проект verify/upstream для rust-anything: копирует ColorBgra.cs из paint.net
// 3.36.7 и генерирует обёртки с аргументами-числами над кодом оригинала.
//
// Использование: node tools/upstream/prepare_harness.mjs [<каталог src оригинала>] [<выходной каталог>]
//
// rust-anything вызывает только public static методы с числовыми аргументами, а у оригинала
// режимы наложения — методы классов, принимающие структуру ColorBgra и наследующие Surface.
// Поэтому:
//   - ColorBgra.cs копируется целиком и без изменений;
//   - из Utility.cs извлекаются дословно несколько статических методов, которых ждёт ColorBgra;
//   - из UserBlendOps.Generated.cs извлекаются дословно тела ApplyStatic и Apply с непрозрачностью.
//
// Сгенерированные файлы лежат в репозитории: их diff можно посмотреть. Скрипт нужен, чтобы
// перегенерировать их после смены checkout оригинала.
//
// Копия ColorBgra.cs тоже лежит в репозитории: обходчик rust-anything уважает .gitignore,
// поэтому исключённый из git файл не попадёт в его драйвер.

import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const repoRoot = resolve(dirname(fileURLToPath(import.meta.url)), "..", "..");
const [srcArg, outArg] = process.argv.slice(2);
const srcDir = resolve(srcArg ?? join(repoRoot, ".original", "refs", "OpenPDN-3.36.7", "src"));
const outDir = resolve(outArg ?? join(repoRoot, "verify", "upstream"));

const GENERATED =
  "// Сгенерировано tools/upstream/prepare_harness.mjs из paint.net 3.36.7 (MIT).\n" +
  "// Код оригинала: Copyright (C) dotPDN LLC, Rick Brewster и участники.\n" +
  "// Уведомление о лицензии — THIRD_PARTY_NOTICES.md в корне репозитория. Не править руками.\n\n";

const read = (...parts) => readFileSync(join(srcDir, ...parts), "utf8");
const write = (name, text) => {
  const path = join(outDir, name);
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, text);
  console.log(`${name}: ${text.split("\n").length} строк`);
};

/** Дословно извлекает метод по началу его сигнатуры: от сигнатуры до парной закрывающей скобки. */
function extractMethod(text, signature, from = 0) {
  const start = text.indexOf(signature, from);
  if (start < 0) {
    throw new Error(`метод не найден: ${signature}`);
  }
  const open = text.indexOf("{", start);
  let depth = 0;
  for (let i = open; i < text.length; i++) {
    if (text[i] === "{") depth++;
    else if (text[i] === "}" && --depth === 0) return text.slice(start, i + 1);
  }
  throw new Error(`не закрыта фигурная скобка: ${signature}`);
}

/** Тело метода между открывающей скобкой и `return ColorBgra.FromUInt32(ret); }`. */
function blendBody(text, signature, from) {
  const start = text.indexOf(signature, from);
  if (start < 0) {
    throw new Error(`метод не найден: ${signature}`);
  }
  const open = start + signature.length - 1;
  const end = text.indexOf("return ColorBgra.FromUInt32(ret); }", open);
  if (end < 0) {
    throw new Error(`не найдён возврат после: ${signature}`);
  }
  return text.slice(open + 1, end).replaceAll("; ", ";\n");
}

// 1. ColorBgra.cs — целиком, без изменений.
const colorBgra = read("Core", "ColorBgra.cs");
{
  const target = join(outDir, "Upstream", "PaintDotNet.Core", "ColorBgra.cs");
  mkdirSync(dirname(target), { recursive: true });
  copyFileSync(join(srcDir, "Core", "ColorBgra.cs"), target);
  console.log(`Upstream/PaintDotNet.Core/ColorBgra.cs: ${colorBgra.split("\n").length} строк (копия)`);
}

// 2. Статические методы Utility, которых ждёт ColorBgra.
const utility = read("Core", "Utility.cs");
const utilityMethods = [
  "public static byte ClampToByte(double x)",
  "public static byte ClampToByte(float x)",
  "public static byte ClampToByte(int x)",
  "public static float Lerp(float from, float to, float frac)",
  "public static double Lerp(double from, double to, double frac)",
  "public static byte FastScaleByteByByte(byte a, byte b)",
].map((signature) => extractMethod(utility, signature).replaceAll(/\s*\n\s*/g, "\n        "));

write(
  "Adapters/Utility.cs",
  GENERATED +
    "using System;\n\nnamespace PaintDotNet\n{\n" +
    "    /// Дословно извлечённые статические методы Utility из Core/Utility.cs.\n" +
    "    internal static class Utility\n    {\n        " +
    utilityMethods.join("\n\n        ") +
    "\n    }\n}\n",
);

// 3. Режимы наложения.
const header = read("Data", "UserBlendOps.Generated.H.cs");
const generated = read("Data", "UserBlendOps.Generated.cs");

const tableRows = [
  ...header.matchAll(/0x([0-9A-Fa-f]{8}),\s*0x([0-9A-Fa-f]{8}),\s*(\d+),?\s*\/\/\s*(\d+)/g),
];
if (tableRows.length !== 256) {
  throw new Error(`ожидалось 256 строк masTable, найдено ${tableRows.length}`);
}
tableRows.forEach(([, , , , index], position) => {
  if (Number(index) !== position) throw new Error(`строка ${position} подписана как делитель ${index}`);
});
const masTable = tableRows
  .map(([, m, a, s, index]) => `            0x${m}, 0x${a}, ${s},  // ${index}`)
  .join("\n");

// Строки вида `DEFINE_STANDARD_OP(Normal, OVER)`; строка `#define DEFINE_STANDARD_OP(...)` не считается.
const ops = [...header.matchAll(/^\s*DEFINE_STANDARD_OP\((\w+),\s*(\w+)\)\s*$/gm)].map((match) => match[1]);
if (ops.length !== 14) {
  throw new Error(`ожидалось 14 режимов наложения, найдено ${ops.length}`);
}

const methods = ops.map((name) => {
  const classStart = generated.indexOf(`sealed class ${name}BlendOp :`);
  const staticBody = blendBody(generated, "public static ColorBgra ApplyStatic(ColorBgra lhs, ColorBgra rhs) {", classStart);

  const opacityStart = generated.indexOf(`private sealed class ${name}BlendOpWithOpacity : UserBlendOp {`, classStart);
  if (opacityStart < 0) throw new Error(`класс ${name}BlendOpWithOpacity не найден`);
  const applyOpacity = extractMethod(generated, "private byte ApplyOpacity(byte a)", opacityStart)
    .replace("private byte ApplyOpacity(byte a)", "byte ApplyOpacity(byte a)")
    .replaceAll("this.opacity", "opacity")
    .replaceAll("; ", ";\n");
  const opacityBody = blendBody(generated, "public override ColorBgra Apply(ColorBgra lhs, ColorBgra rhs) {", opacityStart);

  const unpack = (signature, body, extra) =>
    `        public static uint ${signature}\n        {\n` +
    "            ColorBgra lhs = ColorBgra.FromUInt32(lhsValue);\n" +
    "            ColorBgra rhs = ColorBgra.FromUInt32(rhsValue);\n" +
    extra +
    indent(body, "            ") +
    "            return ret;\n        }\n";
  const indent = (text, pad) => text.trimEnd().split("\n").map((line) => pad + line).join("\n") + "\n";

  return (
    unpack(`${name}(uint lhsValue, uint rhsValue)`, staticBody, "") +
    "\n" +
    unpack(
      `${name}WithOpacity(uint lhsValue, uint rhsValue, byte opacity)`,
      opacityBody,
      "            // Дословно: private byte ApplyOpacity(byte a) из класса " + name + "BlendOpWithOpacity.\n" +
        indent(applyOpacity, "            ") + "\n",
    )
  );
});

write(
  "Adapters/BlendOps.cs",
  GENERATED +
    "using System;\n\nnamespace PaintDotNet.Upstream\n{\n" +
    "    /// <summary>\n" +
    "    /// Режимы наложения paint.net: дословные тела ApplyStatic и Apply с непрозрачностью\n" +
    "    /// из Data/UserBlendOps.Generated.cs. Цвет — упакованное значение ColorBgra.Bgra.\n" +
    "    /// </summary>\n" +
    "    public static class BlendOps\n    {\n" +
    "        private static readonly uint[] masTable =\n        {\n" +
    masTable + "\n        };\n\n" +
    methods.join("\n") +
    "    }\n}\n",
);

console.log(`режимы: ${ops.join(", ")}`);
