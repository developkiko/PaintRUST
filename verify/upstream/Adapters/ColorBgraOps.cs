// Обёртки над статическими функциями ColorBgra оригинала (Upstream/PaintDotNet.Core/ColorBgra.cs).
//
// rust-anything передаёт только числа и массивы чисел, поэтому цвет идёт упакованным
// значением ColorBgra.Bgra: младший байт — B, затем G, R, старший — A. Каждая обёртка
// только упаковывает и распаковывает аргументы, вычисления делает оригинал.

using System;

namespace PaintDotNet.Upstream
{
    public static class ColorBgraOps
    {
        private static ColorBgra Unpack(uint value)
        {
            return ColorBgra.FromUInt32(value);
        }

        public static uint BgraToUInt32(byte b, byte g, byte r, byte a)
        {
            return ColorBgra.BgraToUInt32(b, g, r, a);
        }

        public static uint FromBgraClampedInt32(int b, int g, int r, int a)
        {
            return ColorBgra.FromBgraClamped(b, g, r, a).Bgra;
        }

        public static uint FromBgraClampedSingle(float b, float g, float r, float a)
        {
            return ColorBgra.FromBgraClamped(b, g, r, a).Bgra;
        }

        // Бросает ArgumentOutOfRangeException.
        public static uint FromOpaqueInt32(int bgr)
        {
            return ColorBgra.FromOpaqueInt32(bgr).Bgra;
        }

        // Бросает InvalidOperationException.
        public static int ToOpaqueInt32(uint value)
        {
            return ColorBgra.ToOpaqueInt32(Unpack(value));
        }

        public static uint NewAlpha(uint value, byte newA)
        {
            return Unpack(value).NewAlpha(newA).Bgra;
        }

        public static double GetIntensity(uint value)
        {
            return Unpack(value).GetIntensity();
        }

        public static byte GetIntensityByte(uint value)
        {
            return Unpack(value).GetIntensityByte();
        }

        public static byte GetMaxColorChannelValue(uint value)
        {
            return Unpack(value).GetMaxColorChannelValue();
        }

        public static byte GetAverageColorChannelValue(uint value)
        {
            return Unpack(value).GetAverageColorChannelValue();
        }

        // ColorBgra.Blend(ca, cb, cbAlpha): цвет cb берётся с альфой cbAlpha вместо собственной.
        public static uint BlendWithAlpha(uint ca, uint cb, byte cbAlpha)
        {
            return ColorBgra.Blend(Unpack(ca), Unpack(cb), cbAlpha).Bgra;
        }

        public static uint LerpSingle(uint from, uint to, float frac)
        {
            return ColorBgra.Lerp(Unpack(from), Unpack(to), frac).Bgra;
        }

        public static uint LerpDouble(uint from, uint to, double frac)
        {
            return ColorBgra.Lerp(Unpack(from), Unpack(to), frac).Bgra;
        }

        public static uint BlendColors4W16IP(uint c1, uint w1, uint c2, uint w2, uint c3, uint w3, uint c4, uint w4)
        {
            return ColorBgra.BlendColors4W16IP(
                Unpack(c1), w1, Unpack(c2), w2, Unpack(c3), w3, Unpack(c4), w4).Bgra;
        }

        // Бросает ArgumentException при разной длине массивов и DivideByZeroException при нулевой сумме весов.
        public static uint BlendColorsWAIP(uint[] colors, uint[] weights)
        {
            return ColorBgra.BlendColorsWAIP(UnpackAll(colors), weights).Bgra;
        }

        // Бросает ArgumentException при разной длине массивов.
        public static uint BlendColorsWFP(uint[] colors, double[] weights)
        {
            return ColorBgra.BlendColorsWFP(UnpackAll(colors), weights).Bgra;
        }

        // ColorBgra.Blend(colors): равные веса.
        public static uint BlendEqual(uint[] colors)
        {
            return ColorBgra.Blend(UnpackAll(colors)).Bgra;
        }

        private static ColorBgra[] UnpackAll(uint[] values)
        {
            ColorBgra[] colors = new ColorBgra[values.Length];
            for (int i = 0; i < values.Length; ++i)
            {
                colors[i] = Unpack(values[i]);
            }
            return colors;
        }
    }
}
