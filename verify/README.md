# Проверка портов против оригинала

Здесь лежит то, чем доказывается точность порта: код paint.net 3.36.7 под .NET и
записанное поведение этого кода. Инструмент — [`rust-anything`](https://github.com/erkamyaman/rust-anything):
он вызывает оригинал, записывает результаты (`record`), затем прогоняет те же входы через
порт и сравнивает (`diff`).

Оригинал для записи — последняя версия paint.net с кодом под лицензией MIT. Это не код 5.x:
у 5.x исходников нет. Совпадение с 3.36.7 доказывает точность переноса, а не совпадение
с поведением paint.net 5.2.

## Устройство

```
verify/
  upstream/                    проект C# — оригинальный код и обёртки для rust-anything
    PdnUpstream.csproj
    Upstream/PaintDotNet.Core/  дословные копии файлов оригинала
    Adapters/                  обёртки с аргументами-числами (генерируются и пишутся руками)
    Shims/                     заглушки типов System.Drawing, которых нет в net10.0
  units/<юнит>/                мост rust-anything для одного файла обёрток
    rust-anything.json         список экспортируемых функций
    cases.jsonl                записанное поведение оригинала — эталон
    src/port.rs                порт: обращается к крейтам ядра
    src/lib.rs, cs/, Cargo.*   сгенеранный мост (JSON-диспетчер поверх P/Invoke)
tools/upstream/                скрипты генерации
```

`rust-anything` вызывает только `public static` методы с аргументами-числами и массивами
чисел. У оригинала режимы наложения — методы классов, принимающие структуру `ColorBgra` и
наследующие `Surface`, поэтому:

- `Upstream/` хранит файлы оригинала без изменений;
- `Adapters/BlendOps.cs` генерируется скриптом: тела методов извлекаются из
  `UserBlendOps.Generated.cs` дословно, обёртка лишь упаковывает и распаковывает цвет
  (`uint` = `ColorBgra.Bgra`);
- `Adapters/Utility.cs` — дословно извлечённые статические методы `Utility`;
- `Adapters/ColorBgraOps.cs` написан руками и только переносит аргументы.

Обходчик `rust-anything` уважает `.gitignore`, поэтому всё, что должно попасть в его
драйвер, отслеживается git.

## Процедура

Нужны .NET SDK 10, Node 22+ и `rust-anything` (`cargo install rust-anything --locked`).
Исходники оригинала — checkout зеркала v3.36.7 в `.original/refs/OpenPDN-3.36.7`.

```sh
# 1. Пересобрать обёртки после смены checkout оригинала
node tools/upstream/prepare_harness.mjs

# 2. Создать мост для файла обёрток
rust-anything analyze verify/upstream
rust-anything bridge verify/upstream Adapters/Example.cs --out verify/units/example --name example --end-state scaffold

# 3. Записать поведение оригинала (случайные входы + целевые)
node tools/verify.mjs example record --inputs inputs.jsonl

# 4. Написать порт в verify/units/example/src/port.rs — он зовёт крейты ядра

# 5. Собрать, сравнить, принять
node tools/verify.mjs example build
node tools/verify.mjs example diff
node tools/verify.mjs example gate
```

Команды для готового юнита запускаются через `node tools/verify.mjs <юнит> <команда>`:
скрипт подставляет абсолютный путь к `verify/upstream`, который `rust-anything` хранит
в `rust-anything.json`.

## Результаты

| Юнит | Файл обёрток | Что проверяет | Случаев | `diff` | `gate` |
| --- | --- | --- | ---: | --- | --- |
| `blend-ops` | `Adapters/BlendOps.cs` | 14 режимов наложения с непрозрачностью и без — `paintrust-core` `blend` | 22 274 | 22 274/22 274, exact | пройден |

Для `blend-ops` добавлены целевые входы (`tools/upstream/blend_ops_inputs.mjs`): все пары
граничных значений альфы, полные сетки каналов, сетки «альфа источника × непрозрачность».
