#!/usr/bin/env node
// Печатает JSONL с целевыми входами для обёрток режимов наложения (verify/upstream):
// граничные значения альфы и каналов, где вероятнее всего расходятся округления.
//
// Использование: node tools/upstream/blend_ops_inputs.mjs > inputs.jsonl
//   rust-anything record verify/units/blend-ops --inputs inputs.jsonl
//
// Цвет упакован как ColorBgra.Bgra: b | g<<8 | r<<16 | a<<24. Каналы берутся разными,
// чтобы перепутанные b/g/r в порте проявились в результате.

const MODES = [
  "Normal", "Multiply", "Additive", "ColorBurn", "ColorDodge", "Reflect", "Glow", "Overlay",
  "Difference", "Negation", "Lighten", "Darken", "Screen", "Xor",
];

const ALPHAS = [0, 1, 2, 3, 63, 64, 65, 126, 127, 128, 129, 190, 191, 253, 254, 255];
const CHANNELS = [0, 1, 2, 127, 128, 129, 254, 255];
const OPACITIES = [1, 2, 63, 64, 127, 128, 129, 190, 254, 255];

const pack = (b, g, r, a) => (((a << 24) | (r << 16) | (g << 8) | b) >>> 0);
const lower = (c) => pack(c, 255 - c, c, 255);
const upper = (c) => pack(c, c, 255 - c, 255);

const lines = [];
const emit = (fn, args) => lines.push(JSON.stringify({ fn, args }));

for (const mode of MODES) {
  // Все пары альф; пара каналов берётся циклически из всех пар граничных каналов.
  const alphaPairs = [];
  for (const dstA of ALPHAS) {
    for (const srcA of ALPHAS) alphaPairs.push([dstA, srcA]);
  }
  const channelPairs = [];
  for (const dstC of CHANNELS) {
    for (const srcC of CHANNELS) channelPairs.push([dstC, srcC]);
  }
  alphaPairs.forEach(([dstA, srcA], index) => {
    const [dstC, srcC] = channelPairs[index % channelPairs.length];
    const lhs = ((dstA << 24) | (lower(dstC) & 0xffffff)) >>> 0;
    const rhs = ((srcA << 24) | (upper(srcC) & 0xffffff)) >>> 0;
    emit(mode, [lhs, rhs]);
  });

  // Полная сетка каналов для четырёх сочетаний альфы.
  for (const [dstA, srcA] of [[255, 255], [255, 128], [128, 255], [128, 128]]) {
    for (const [dstC, srcC] of channelPairs) {
      emit(mode, [((dstA << 24) | (lower(dstC) & 0xffffff)) >>> 0, ((srcA << 24) | (upper(srcC) & 0xffffff)) >>> 0]);
    }
  }

  // То же с непрозрачностью: полная сетка «альфа источника × непрозрачность».
  for (const srcA of ALPHAS) {
    for (const opacity of OPACITIES) {
      emit(`${mode}WithOpacity`, [pack(10, 200, 130, 255), pack(220, 40, 90, srcA), opacity]);
      emit(`${mode}WithOpacity`, [pack(10, 200, 130, 64), pack(220, 40, 90, srcA), opacity]);
    }
  }
  for (const opacity of OPACITIES) {
    for (const [dstC, srcC] of channelPairs) {
      emit(`${mode}WithOpacity`, [
        ((255 << 24) | (lower(dstC) & 0xffffff)) >>> 0,
        ((255 << 24) | (upper(srcC) & 0xffffff)) >>> 0,
        opacity,
      ]);
    }
  }
}

process.stdout.write(lines.join("\n") + "\n");
