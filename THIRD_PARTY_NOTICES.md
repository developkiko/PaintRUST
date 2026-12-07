# Third-party notices

Части этого проекта являются портом кода paint.net версии 3.36.7 — последней версии,
выпущенной под лицензией MIT. Ниже приведены уведомление об авторских правах и текст лицензии,
которые эта лицензия требует сохранять вместе с существенными частями кода.

## paint.net 3.36.7 (MIT)

Источник: зеркала исходного кода v3.36.7, например https://github.com/rivy/OpenPDN.

```
Paint.NET
Copyright (C) dotPDN LLC, Rick Brewster, Chris Crosetto, Tom Jackson, Michael Kelsey, Brandon Ortiz, Craig Taylor, Chris Trevino, and Luke Walker.
Portions Copyright (C) Microsoft Corporation. All Rights Reserved.

This software is licensed as per the MIT License below, but with three (3) exceptions:

* Exception 1: The Paint.NET logo and icon artwork are Copyright (C) Rick Brewster. They are
  covered by the Creative Commons Attribution-NonCommercial-NoDerivs 2.5 license
  (http://creativecommons.org/licenses/by-nc-nd/2.5/).

* Exception 2: "Resource assets" (.RESOURCES, .RESX, .PNG files and the resources embedded in
  PaintDotNet.Resources.dll) are covered by the Creative Commons
  Attribution-NonCommercial-NoDerivs 2.5 license. Derivative works of the resource assets are
  permitted only to provide a translation.

* Exception 3: The GPC source code may not be used in a commercial application without a
  GPC Commercial Use Licence from The University of Manchester.

MIT License: http://www.opensource.org/licenses/mit-license.php

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and
associated documentation files (the "Software"), to deal in the Software without restriction,
including without limitation the rights to use, copy, modify, merge, publish, distribute,
sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or
substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING
BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM,
DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
```

### Что из этого следует для проекта

- **Код** (исключения не затрагивают): порт разрешён, уведомление сохраняется.
- **Логотип, иконки, графика панели инструментов, ресурсы интерфейса** (`.resx`, `.resources`,
  `.png` из дистрибутива): условия запрещают производные. В проект не копируются; иконки и
  тексты интерфейса — собственные.
- **GPC** (библиотека отсечения полигонов): без коммерческой лицензии не используется.
  Операции над выделением считаются собственной реализацией.

Исключения выше приведены в сокращённом пересказе; полную формулировку даёт `License.txt`
в дистрибутиве исходников 3.36.7 (`src/Resources/Files/License.txt`, редакция от 1 июня 2008 г.).
