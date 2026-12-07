// Заглушки двух типов System.Drawing, на которые ссылается ColorBgra.cs оригинала.
//
// Без Windows Desktop в net10.0 сборки System.Drawing.Common нет, а драйвер rust-anything
// собирается под net10.0. Заглушки нужны только для компиляции; в функциях, поведение
// которых записывается (арифметика цвета), эти типы не участвуют.

namespace System.Drawing
{
    public struct Color
    {
        public byte A { get; }
        public byte R { get; }
        public byte G { get; }
        public byte B { get; }

        private Color(byte a, byte r, byte g, byte b)
        {
            A = a;
            R = r;
            G = g;
            B = b;
        }

        public static Color FromArgb(int alpha, int red, int green, int blue)
        {
            return new Color((byte)alpha, (byte)red, (byte)green, (byte)blue);
        }
    }
}

namespace System.Drawing.Imaging
{
    public enum PixelFormat
    {
        Format32bppArgb = 2498570,
    }
}
