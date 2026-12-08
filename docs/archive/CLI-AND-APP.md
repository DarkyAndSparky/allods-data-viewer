# CLI и приложение

Полный справочник команд `adv`, команд обмена между интерфейсом и ядром, экранов и состояний.

Реализовано в 0.1.1: `adv info`, `list` (`--filter` со звёздочкой вместо `--glob`, `--long`, `--sort`), `extract` (`-o`, `--filter`, `--raw`, `--overwrite`, `--flat`), `loc dump` (`--format csv|tsv|json`, `--entry`, `-o`, `--bom`), `search` (`--keys`, `--limit`; файл или папка с `.loc` и `.pak`). Коды выхода: 0, 1, 2 (часть пропущена или файлы уже были). Остальное ниже — предложение. С 0.1.13 `audio export <файл> -o папка` декодирует звук сам (встроенный декодер Vorbis, WAV 16 бит, без внешних программ); `--vgmstream <путь>` включает внешний vgmstream-cli. С 0.1.12 `db find <папка|пак...> [-o папка]` находит базы ресурсов внутри паков по сигнатуре (12 байт версии) и копирует их. С 0.1.11 `geom info <file>` и `geom obj <file> -o out.obj [--stride N]` читают геометрию модели (вершины, UV, треугольники) и пишут OBJ; ширина вершины угадывается, `--stride` задаёт вручную; скелет и подсетки не разобраны. С 0.1.11, если нет `.xdb` и базы, `tex convert` и `tex info` угадывают размер и формат по размеру данных (формат из блоков альфы; размер: список кандидатов, `--index N` выбирает другого; `--tdb textures_database.bin` берёт выбор автора списка; проверено на 438 текстурах: точно 318, среди кандидатов ещё 108). С 0.1.10 `tex convert --db <pack.bin> [--db-id N]` берёт размер и формат из базы ресурсов: текстура ищется по имени файла среди именованных `(Texture).xdb` (проверено только до разбора, на реальном `.bin` из пака не запускалось). С 0.1.9 есть `db textures <pack.bin> [--filter --json]` (тип, ширина, высота, mip объектов Texture; раскладка проверена, но `realWidth` не отличается от `width`). С 0.1.7 есть `db info <pack.bin>`, `db list [--filter --json]`, `db packs` (контейнер базы ресурсов V2 x64: версия, структуры, имена ресурсов, список паков; в списке виден тип корневого объекта; поля объектов пока не декодируются). С 0.1.6 `tex convert` и `tex info` сами читают размер и формат из `.xdb` рядом с файлом (`--size` и `--dxt` теперь необязательны; `--crop` обрезает PNG до `realWidth x realHeight`). С 0.1.5 есть `audio list <банк>` (читает `.fsb` и `.bsb` сам) и `audio export <банк> -o <папка> [--vgmstream <путь>]` (WAV через внешний `vgmstream-cli`; путь также из `ADV_VGMSTREAM` или PATH; `.bsb` распаковывается во временный файл, который удаляется). MP3 и OGG пока нет. С 0.1.3 есть `tex info <файл>` и `tex convert <файл> --size ШxВ --dxt 1|3|5 [--format png|dds] [--mip K] -o <файл>` (рядом лежащий `.hi.bin` подхватывается сам; `--size` и `--dxt` обязательны, пока нет базы). С 0.1.2 есть `verify <pak|папка>` (код выхода 1 при проблемах) и `--json` у `info` и `list`. Не сделано: `--glob`, `--jobs`, `--regex`, `--ignore-case` (поиск всегда без учёта регистра). Список команд согласован с `docs/ROADMAP-DETAILED.md`.

## 0. Реализовано в 0.1.93 (сверено с `adv --help`)

Ниже полный список команд, которые есть в `adv` сейчас; описания (на английском) и флаги взяты из встроенной справки. Всё, что в разделах 1–3 не совпадает с этим списком (`adv video`, `adv model`, `adv pack`, `--jobs`, `--lame`, `--format ogg`, глобальные `--json`, `--quiet`, `--lang`), в коде **не реализовано** и остаётся предложением.

| Команда | Что делает | Флаги |
| --- | --- | --- |
| `adv info [OPTIONS] <PAK>` | Show summary information about a `.pak` archive | `--json` |
| `adv tree [OPTIONS] <PAK>` | Show the directory tree of a `.pak` archive with file counts and guessed file kinds | `--dir` `--depth` |
| `adv list [OPTIONS] <PAK>` | List the entries of a `.pak` archive | `--filter` `--long` `--sort` `--json` |
| `adv verify <PATH>` | Check the CRC32 of every entry in a `.pak` or in all `.pak` files of a folder | — |
| `adv blobs <FILE>` | List the blobs (id, offset, size) of a geometry, animation or map chunk file | — |
| `adv bev [OPTIONS] <FILE>` | Read a `.bev` FMOD event project: project name, wave banks, categories and the names found in it. `--unpack` writes the inflated file; `--json` prints a document | `--json` `--unpack` |
| `adv anim [OPTIONS] <FILE>` | Read an animation clip (`X.(SkeletalAnimation).bin`): frame rate, frames, bone names and the material tracks (texture scrolling, transparency). `--json` for a document | `--json` |
| `adv geom info [OPTIONS] <FILE>` | Show vertex and triangle counts and the guessed vertex size | `--stride` |
| `adv geom glb [OPTIONS] --output <OUTPUT> <FILE>` | Write the mesh as a binary glTF 2.0 file (`.glb`): positions, UVs, triangles | `-o, --output` `--stride` `--anim` |
| `adv geom obj [OPTIONS] --output <OUTPUT> <FILE>` | Write the mesh as Wavefront OBJ (positions, UVs, triangles) | `-o, --output` `--stride` |
| `adv db info <FILE>` | Show version, struct types and sizes of a database | — |
| `adv db packs <FILE>` | List the `.pak` files the database refers to | — |
| `adv db find [OPTIONS] [PATHS]...` | Find resource databases inside `.pak` files by their signature. Prints pak, entry, size, signature (hex) and the client the signature belongs to (`unknown` when it is not known) | `-o, --output` |
| `adv db textures [OPTIONS] <FILE>` | List the `Texture` objects (type, size, mips); `--json` for a document | `--filter` `--json` |
| `adv db sound [OPTIONS] <FILE>` | Show the sounds of characters (`CharacterSoundVariation`) and the sound projects (32-bit layout) | `--filter` |
| `adv db list [OPTIONS] <FILE>` | List the named resources of a database with their database ids | `--filter` `--json` |
| `adv audio list <FILE>` | List the streams of a bank: name, rate, channels, duration | — |
| `adv audio export [OPTIONS] --output <OUTPUT> <FILE>` | Decode all streams to WAV (built-in decoders: Vorbis, CELT, IMA ADPCM, PCM; `--vgmstream` uses an external tool) | `-o, --output` `--vgmstream` `--format` |
| `adv tex info <FILE>` | Show the mip levels stored in a texture `.bin` (and its `.hi.bin`, if present) | — |
| `adv tex convert [OPTIONS] --output <OUTPUT> <FILE>` | Convert a texture to PNG or DDS. Width, height and format are not stored in the file, so they must be given | `--size` `--dxt` `--db` `--db-id` `--tdb` `--index` `--crop` `--format` `--mip` `-o, --output` |
| `adv loc dump [OPTIONS] <FILE>` | Print all items of a `.loc` file (plain or inside a `.pak` via `--entry`) | `--entry` `--format` `-o, --output` `--bom` |
| `adv search [OPTIONS] <PATH> <QUERY>` | Search texts and keys in `.loc` files (a file, or a folder with `.loc` and `.pak` files) | `--keys` `--limit` |
| `adv extract [OPTIONS] --output <OUTPUT> <PAK>` | Extract entries from a `.pak` archive into a folder | `-o, --output` `--filter` `--raw` `--overwrite` `--flat` |

Коды выхода: 0 успех, 1 ошибка, 2 часть пропущена (как в разделе 1); неверные аргументы даёт clap.

## 1. Общие правила CLI

| Правило | Значение |
| --- | --- |
| Глобальные флаги | `--json` (машинный вывод в stdout), `--quiet` (без прогресса), `--no-color`, `--lang ru|en` |
| stdout и stderr | данные в stdout, прогресс, предупреждения и ошибки в stderr; при `--json` stdout содержит ровно один JSON-документ или по одной строке JSON на запись (`--json-lines`, для длинных списков) |
| Коды выхода | `0` успех; `1` ошибка (файл, формат, предел); `2` частичный успех (часть элементов пропущена); `64` неверные аргументы (как у clap); `130` отменено |
| Пути | принимаются в форме для текущей ОС; пути внутри паков всегда с `/` |
| Перезапись | `extract` не перезаписывает файлы без `--overwrite`; запись идёт во временный файл и только потом переименовывается |
| Не меняет игру | CLI никогда не пишет внутрь исходных `.pak`; вывод всегда в явно указанную папку `-o` |
| Схемы JSON | в каждом JSON-ответе поле `schema` (число); поля только добавляются в рамках одного номера |
| Отмена | `Ctrl+C` прерывает операцию, дописанные файлы целы, недописанный удаляется |
| Сеть | CLI и приложение не делают сетевых запросов вообще |

Форма ошибки в `--json`: `{ "schema": 1, "error": { "kind": "Format", "message": "...", "file": "...", "offset": 1234 } }`. Поля `file` и `offset` необязательны.

## 2. Команды по этапам

### M1: архивы и локализация

| Команда | Аргументы и флаги | Результат |
| --- | --- | --- |
| `adv info <файл>` | файл: `.pak`, `.loc`, или другой известный | формат (`Kind`), размер, слой zlib, для `.loc` раскладка и число элементов, для `.pak` число записей |
| `adv geom info <file>` | `--stride <N>` | заголовок геометрии, список костей с родителями и число вершин с весами |
| `adv list <pak \| папка>` | `--glob <шаблон>` (многократно), `--sort name\|size`, `--long` | по строке на запись: путь; с `--long` ещё размер, сжатый размер, CRC32, метод, имя пака |
| (приложение) `allods-data-viewer` | перетаскивание папки или `.pak` в окно | окно: дерево папок и архивов, поиск по имени файла во всех папках и .pak, фильтр по типу (текст, текстуры, модели, звук, видео, базы) и сортировка (имя, размер, тип), выбор папки и «Сохранить как…» (файл, PNG, WAV, OBJ, glTF), предпросмотр текста, текстур (с выбором размера), звука, видео (только заголовок), анимаций (только заголовок), 3D-моделей без текстур; список файлов с изменяемой шириной и сворачиванием; строка состояния: версия программы, версия данных игры (`Profiles/game.version`), число файлов и архивов, счётчики по типам, по клику на счётчик показываются все файлы этого типа; RU/EN. Код: `crates/desktop` (тонкая оболочка Tauri), `crates/session` (дерево и чтение), `core::preview` (предпросмотр) |
| `adv geom glb <file> -o <out.glb>` | `--stride <N>`, `--anim <клип.bin>` | модель в бинарный glTF 2.0 (позиции, UV, треугольники, скелет и веса вершин, если читаются; без текстур). С `--anim` добавляется клип скелетной анимации той же модели (перенос и поворот костей, без масштаба). Проверено: файл AirElemental (2799 вершин, 5453 треугольника) читается загрузчиком GLTFLoader из Three.js. В окне — кнопка «Сохранить как glTF» |
| `adv tree <pak>` | `--dir <путь>`, `--depth <N>` (по умолчанию 2) | дерево каталогов: папки с числом файлов, файлы с предполагаемым типом (text, texture, audio, video, database, other) по расширению; тот же модуль `browse` ядра будет питать дерево файлов в приложении (M5) |
| `adv extract <источник> <путь \| шаблон> -o <папка>` | `--raw` (не снимать слой zlib), `--overwrite`, `--flat` (без подпапок), `--jobs N` | файлы на диске; итог: сколько извлечено, пропущено, ошибок; коллизии имён перечислены |
| `adv search <папка> <текст>` | `--keys`, `--text`, `--regex`, `--ignore-case`, `--limit N` | найденные пары (файл, ключ, фрагмент текста) |
| `adv loc dump <файл>` | `--format csv\|json\|tsv`, `--bom`, `-o <файл>` | все записи `.loc` (ключ, текст) |
| `adv verify <pak \| папка>` | `--jobs N` | проверяет CRC32 всех записей и выводит итог (**предложение**, из идеи цепочки хешей аудита ядра) |

Пример ответа `adv list --json` (по строке на запись при `--json-lines`):

```json
{ "schema": 1, "pack": "Texts.pak", "path": "Bin/pack.rus.loc", "size": 47185920, "packed": 12345678, "crc32": "1A2B3C4D", "method": "deflate" }
```

Значения в примере выдуманы для показа формы, реальных данных они не изображают.

### M2–M4: текстуры, звук, видео

| Команда | Аргументы и флаги | Результат |
| --- | --- | --- |
| `adv tex convert <файл>` | `--format png\|dds`, `--size ШxВ` (до появления базы), `--dxt 1\|3\|5`, `--mips N`, `--mip K` (какой уровень в PNG) | картинка в указанном формате |
| `adv audio list <банк>` | `--json` | потоки: номер, имя, частота, каналы, длительность |
| `adv audio export <банк \| папка> -o <папка>` | `--format wav\|ogg\|mp3`, `--jobs N`, `--lame <путь>` | массовый экспорт; `mp3` только если найден `lame`/`ffmpeg`, иначе понятная ошибка |
| `adv video info <файл>` | | контейнер Ogg, потоки, кодеки, длительность, размер кадра (пока `draft`) |
| `adv video extract <pak> -o <папка>` | `--glob` | извлекает `.ogv` |

Если формат ещё `unknown` или `draft`, команда не выдумывает результат: она пишет предупреждение «формат не подтверждён» или отказывается.

### M6–M10: базы, модели, упаковка

| Команда | Аргументы и флаги | Результат |
| --- | --- | --- |
| `adv db info <база>` | | версия (хеш), V1 или V2, x86 или x64, число ресурсов, список Packs |
| `adv db list <база>` | `--type tga\|bin\|ogv\|...`, `--glob` | ресурсы с именами и ссылками на паки |
| `adv db export <база> -o <папка>` | `--format json\|xml` | таблицы в файлы (только для версий с известными структурами) |
| `adv model export <модель>` | `--format gltf\|glb`, `--with-textures` | файл glTF и текстуры PNG (пока формат `unknown`) |
| `adv pack <папка> -o <новый.pak>` | `--store\|--deflate`, `--level N`, `--manifest` | собирает **новый** `.pak` (ZIP), никогда не правит существующий; отказывается писать в папку клиента игры без `--i-know` |

## 3. Приложение (Tauri): команды между интерфейсом и ядром

Интерфейс (TypeScript) ничего не читает с диска сам. Он вызывает команды Rust. Каждая команда принимает строгую схему аргументов и валидируется на стороне Rust. Доступ к папкам получается только через диалог выбора файла от пользователя (см. `docs/SECURITY-AND-QUALITY.md`).

| Команда IPC | Вход | Выход |
| --- | --- | --- |
| `open_source` | путь, выбранный в диалоге | идентификатор источника, число паков и записей |
| `list_entries` | ид источника, фильтр, страница | страница записей (виртуальный список, не все сразу) |
| `preview` | ид источника, путь | данные предпросмотра по типу: текст, картинка RGBA, дорожка PCM, целый файл для видео, массивы вершин для модели |
| `search` | ид источника, запрос | результаты потоком (события) |
| `export` | список путей, формат, папка из диалога | ид задачи; прогресс событиями |
| `cancel` | ид задачи | признак отмены выставлен |
| `settings_get`, `settings_set` | ключи и значения | настройки (язык, папка клиента, путь к `lame`/`ffmpeg`) |

Тяжёлые данные (картинки, звук, вершины) передаются бинарным ответом, не JSON-строкой. Списки больше 1000 записей постраничные. Недопустимо: читать весь 71-мегабайтный `.loc` в интерфейс.

## 4. Экраны и состояния

Макет интерфейса описан в `docs/archive/ROADMAP-DETAILED.md` (раздел 6). Детали состояний:

| Экран | Состояния |
| --- | --- |
| Старт | пусто («выберите папку клиента»), загрузка с прогрессом, ошибка (папка не похожа на клиент) |
| Дерево файлов | пусто, фильтр без результатов, список на тысячи записей (виртуализация) |
| Предпросмотр | загрузка, готово, «формат не подтверждён» (`draft`/`unknown`), ошибка разбора с деталями для багрепорта, нет декодера |
| Экспорт | выбор формата и папки, шаблон имён, прогресс, отмена, итог с ошибками |
| Настройки | язык, папка клиента, путь к внешним программам |
| О проекте | уже есть (M0): версия, лицензия, юридическое примечание |

## 5. Горячие клавиши (предложение)

| Клавиши | Действие |
| --- | --- |
| `Ctrl+O` | открыть папку клиента или `.pak` |
| `Ctrl+F` | поиск по именам; `Ctrl+Shift+F` поиск по текстам |
| `Ctrl+E` | экспорт выделенного |
| `↑` `↓` | движение по списку |
| `Space` | воспроизведение / пауза звука и видео |
| `Esc` | закрыть диалог, отменить экспорт |
| `F1` | окно «О проекте» |

## 6. Строки интерфейса (i18n)

Все тексты проходят через `web/src/i18n.ts` (языки `ru` и `en`, язык по умолчанию определяется по языку системы). Ключи делаются плоскими со смысловыми префиксами: `app.*`, `menu.*`, `list.*`, `preview.*`, `export.*`, `error.*`, `about.*`. Тест проверяет, что у каждого ключа есть оба перевода. Игровые тексты (из `.loc`) переводу не подлежат и показываются как есть.

## 7. Открытые вопросы по этой части

- Работаем ли с `adv pack` в папку клиента игры или только в свою (предложение: только в свою, замена файлов клиента может нарушить правила игры и апдейтер).
- Нужна ли команда «сравнить две версии клиента» (`adv diff`), в плане будущего она есть.
- Формат CSV: разделитель `,` или `;` (в русском Excel ожидается `;`). Предложение: `--delimiter`, по умолчанию `,`.

### `adv blobs <файл>`

Печатает список блоков (id, смещение, размер) файла геометрии, анимации или чанка карты. Нужна для изучения неизвестных файлов: после неё видно, из скольких частей файл состоит и какого они размера.
