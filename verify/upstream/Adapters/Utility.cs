// Сгенерировано tools/upstream/prepare_harness.mjs из paint.net 3.36.7 (MIT).
// Код оригинала: Copyright (C) dotPDN LLC, Rick Brewster и участники.
// Уведомление о лицензии — THIRD_PARTY_NOTICES.md в корне репозитория. Не править руками.

using System;

namespace PaintDotNet
{
    /// Дословно извлечённые статические методы Utility из Core/Utility.cs.
    internal static class Utility
    {
        public static byte ClampToByte(double x)
        {
        if (x > 255)
        {
        return 255;
        }
        else if (x < 0)
        {
        return 0;
        }
        else
        {
        return (byte)x;
        }
        }

        public static byte ClampToByte(float x)
        {
        if (x > 255)
        {
        return 255;
        }
        else if (x < 0)
        {
        return 0;
        }
        else
        {
        return (byte)x;
        }
        }

        public static byte ClampToByte(int x)
        {
        if (x > 255)
        {
        return 255;
        }
        else if (x < 0)
        {
        return 0;
        }
        else
        {
        return (byte)x;
        }
        }

        public static float Lerp(float from, float to, float frac)
        {
        return (from + frac * (to - from));
        }

        public static double Lerp(double from, double to, double frac)
        {
        return (from + frac * (to - from));
        }

        public static byte FastScaleByteByByte(byte a, byte b)
        {
        int r1 = a * b + 0x80;
        int r2 = ((r1 >> 8) + r1) >> 8;
        return (byte)r2;
        }
    }
}
