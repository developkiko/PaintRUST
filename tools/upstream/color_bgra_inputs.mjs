#!/usr/bin/env node
// Печатает JSONL с целевыми входами для обёрток ColorBgra (verify/upstream):
// границы диапазонов, ошибки оригинала, граничные значения альфы и весов.
//
// Использование: node tools/upstream/color_bgra_inputs.mjs > inputs.jsonl
//   node tools/verify.mjs color-bgra record --inputs inputs.jsonl

const ALPHAS = [0, 1, 2, 64, 127, 128, 129, 254, 255];
const CHANNELS = [0, 1, 2, 127, 128, 129, 254, 255];

const pack = (b, g, r, a) => (((a << 24) | (r << 16) | (g << 8) | b) >>> 0);
const withAlpha = (rgb, a) => (((a << 24) | (rgb & 0xffffff)) >>> 0);

const lines = [];
const emit = (fn, args) => lines.push(JSON.stringify({ fn, args }));

// Пиксели: канал c во всех комбинациях «один канал отличается».
const pixels = [];
for (const a of ALPHAS) {
  for (const c of CHANNELS) {
    pixels.push(pack(c, c, c, a), pack(c, 255 - c, c, a), pack(255 - c, c, c, a), pack(c, c, 255 - c, a));
  }
}

for (const bgr of [-2147483648, -1, 0, 1, 0xabcdef, 0xfffffe, 0xffffff, 0x1000000, 0x7fffffff]) {
  emit("FromOpaqueInt32", [bgr]);
}
for (const value of [0xff000000, 0xffffffff, 0x00ffffff, 0x7effffff, 0xff112233, 0xfeffffff, 0x01ffffff]) {
  emit("ToOpaqueInt32", [value]);
}
for (const [b, g, r, a] of [[0, 0, 0, 0], [255, 255, 255, 255], [1, 2, 3, 4], [128, 64, 32, 16]]) {
  emit("BgraToUInt32", [b, g, r, a]);
}
for (const v of [[-1, -255, -300, 0], [256, 300, 254, 255], [127, 128, 0, 255], [0, 0, 0, 0]]) {
  emit("FromBgraClampedInt32", v);
}
for (const v of [[-0.5, 254.9, 255.1, 127.5], [1e10, -1e10, 0.4, 254.6], [128, 64, 32, 16], [1.9, 255.999, -0.0, 0.999]]) {
  emit("FromBgraClampedSingle", v);
}

for (const a of [0, 1, 127, 128, 255]) {
  for (const newA of [0, 1, 127, 128, 254, 255]) {
    emit("NewAlpha", [pack(10, 20, 30, a), newA]);
  }
}

// Яркость: серая шкала целиком и чистые каналы.
for (let c = 0; c <= 255; ++c) {
  const gray = pack(c, c, c, 255);
  emit("GetIntensity", [gray]);
  emit("GetIntensityByte", [gray]);
  emit("GetAverageColorChannelValue", [pack(c, 255 - c, c, 0)]);
  emit("GetMaxColorChannelValue", [pack(255 - c, c, c, 0)]);
  emit("GetIntensity", [pack(c, 0, 0, 255)]);
  emit("GetIntensityByte", [pack(0, c, 0, 255)]);
}

for (let i = 0; i < pixels.length; i += 7) {
  for (const cbAlpha of [0, 1, 127, 128, 254, 255]) {
    emit("BlendWithAlpha", [pixels[i], pixels[(i * 13 + 5) % pixels.length], cbAlpha]);
  }
}

const fracs = [-2, -1, -0.5, -1e-9, 0, 1e-9, 0.00390625, 0.1, 0.25, 0.4999, 0.5, 0.49999999, 0.9999999, 1, 1.0000001, 1.5, 2, 1e6];
const lerpPairs = [
  [pack(0, 0, 0, 0), pack(255, 255, 255, 255)],
  [pack(255, 255, 255, 255), pack(0, 0, 0, 0)],
  [pack(1, 254, 127, 3), pack(200, 40, 128, 250)],
  [pack(128, 128, 128, 128), pack(128, 128, 128, 128)],
];
for (const [from, to] of lerpPairs) {
  for (const frac of fracs) {
    emit("LerpSingle", [from, to, frac]);
    emit("LerpDouble", [from, to, frac]);
  }
}

const corners = [pack(0, 0, 0, 255), pack(255, 255, 255, 255), pack(200, 100, 50, 128), pack(10, 20, 30, 0)];
const weightSets = [
  [16384, 16384, 16384, 16384],
  [65536, 0, 0, 0],
  [0, 0, 0, 65536],
  [1, 1, 1, 1],
  [32768, 32768, 0, 0],
  [65535, 1, 0, 0],
  [0, 0, 0, 0],
  [65536, 65536, 65536, 65536],
];
for (const [w1, w2, w3, w4] of weightSets) {
  emit("BlendColors4W16IP", [corners[0], w1, corners[1], w2, corners[2], w3, corners[3], w4]);
  emit("BlendColors4W16IP", [corners[3], w1, corners[2], w2, corners[1], w3, corners[0], w4]);
}

const colorSets = [
  [],
  [corners[0]],
  [corners[0], corners[1]],
  [corners[2], corners[3]],
  corners,
  [corners[3], corners[3]],
  [...corners, pack(1, 2, 3, 254), pack(255, 0, 0, 1)],
];
const integerWeights = [[], [0], [1], [0, 0], [1, 2], [65536, 32768], [4294967295, 1], [1, 1, 1, 1], [1000000, 1]];
const floatWeights = [[], [0], [0.5], [0.0, 0.0], [1, 2], [-1, 2], [0.25, 0.75], [1e308, 1e308], [1, 1, 1, 1]];
colorSets.forEach((colors, index) => {
  emit("BlendEqual", [colors]);
  emit("BlendColorsWAIP", [colors, integerWeights[index % integerWeights.length]]);
  emit("BlendColorsWFP", [colors, floatWeights[index % floatWeights.length]]);
});
// Разная длина массивов — ArgumentException у обеих взвешенных версий.
emit("BlendColorsWAIP", [[corners[0]], [1, 2]]);
emit("BlendColorsWFP", [[corners[0], corners[1]], [1]]);
// Все веса нулевые при непустом наборе — DivideByZeroException у целой версии.
emit("BlendColorsWAIP", [[corners[0], corners[1]], [0, 0]]);

process.stdout.write(lines.join("\n") + "\n");
