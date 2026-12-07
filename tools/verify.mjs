#!/usr/bin/env node
// Запускает команду rust-anything для юнита из verify/units, подставив путь к проекту-
// обёртке, вычисленный для текущего checkout.
//
// rust-anything хранит в verify/units/<юнит>/rust-anything.json абсолютный путь к
// verify/upstream. На другой машине он другой, поэтому команды для юнитов запускаются
// только через этот скрипт.
//
// Использование: node tools/verify.mjs <юнит> <команда> [аргументы...]
// Пример:      node tools/verify.mjs blend-ops record --inputs inputs.jsonl

import { spawnSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const repoRoot = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const [unit, command, ...args] = process.argv.slice(2);

if (!unit || !command) {
  console.error("использование: node tools/verify.mjs <юнит> <команда> [аргументы...]");
  process.exit(2);
}

const unitDir = join(repoRoot, "verify", "units", unit);
const manifestPath = join(unitDir, "rust-anything.json");
if (!unitDir || !readFileSync(manifestPath, "utf8")) {
  console.error(`нет ${manifestPath}: сначала выполните bridge`);
  process.exit(2);
}

const root = join(repoRoot, "verify", "upstream");
const manifest = JSON.parse(readFileSync(manifestPath, "utf8"));
if (manifest.root !== root) {
  manifest.root = root;
  writeFileSync(manifestPath, JSON.stringify(manifest, null, 2) + "\n");
}

const result = spawnSync("rust-anything", [command, unitDir, ...args], { stdio: "inherit" });
process.exit(result.status ?? 1);
