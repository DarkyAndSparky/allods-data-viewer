# Список упущений (рабочий документ, русский)

> Внимание: документ описывает состояние на версию 0.1.0 и частично устарел. Первый проход обновления (0.1.93, A-08): исправлены статусы G-10 и G-15, остальные строки не пересматривались; полный пересмотр остаётся в [SPEC-audit-and-modding.md](SPEC-audit-and-modding.md) (A-08).

Состояние на 2026-11-09, версия проекта 0.1.0 (веха M0). Составлен по сверке проекта с правилами пакета «AI Agent Engineering Pack v2.0» и с документами безопасности das-forge-core. Формат как в `audit-findings.md` ядра.

## Как читать

- **Проверка**: `✔` проверено мной сейчас (файл прочитан или команда запущена в песочнице Linux); `○` по рассуждению или по памяти, не проверено.
- **Серьёзность**: high, medium, low.
- **Статус**: «закрыто» значит, что исправление лежит в этой поставке (v4), но его ещё не собирали на вашей машине и в GitHub Actions.
- Что запускалось в песочнице сегодня: `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test` (7 тестов Rust), `npm run typecheck`, `npm test` (11 тестов), `npm run build`, `node --test` (41 тест скриптов). Всё прошло. Windows и GitHub Actions не запускались.

## Сводная таблица

| ID | Серьёзность | Упущение | Проверка | Статус |
|---|---|---|---|---|
| G-01 | high | В репозитории не было правил для ИИ-агента (CLAUDE.md, `.claude/`) | ✔ | закрыто |
| G-02 | medium | Решения жили в чате и документе, ADR не было | ✔ | частично: ADR-0001…0003 |
| G-03 | medium | Отчёты о работе не разделяли «проверено» и «не проверено» | ✔ | процесс: метки в `WORKFLOW.md` |
| G-04 | high | Windows-сборка проверена владельцем 2026-11-11 (0.1.3); CI на GitHub не проверен | ✔ | частично закрыто |
| G-05 | high | Нет проверки зависимостей и лицензий в CI | ✔ | закрыто; `cargo deny check` прошёл в песочнице |
| G-06 | medium | Не был закреплён тулчейн (CI брал «stable») | ✔ | закрыто `rust-toolchain.toml` |
| G-07 | medium | Версии GitHub Actions сверены (checkout v7, setup-node v7, codeql v4, gitleaks v3), по SHA не закреплены | ○ | частично закрыто |
| G-08 | medium | Защита «игровых данных нет в репозитории» держалась на `.gitignore` | ✔ | закрыто `check-repo.mjs` |
| G-09 | low | Тяжёлые файлы: `icon.icns` 1,7 МБ, `docs/assets/logo.png` 1,1 МБ | ✔ | открыто |
| G-10 | low | Нет CHANGELOG, скрипта выпуска, SBOM, подписи Windows-сборки | ✔ | частично: `docs/CHANGELOG.md` и `scripts/version.mjs` есть; SBOM и подпись сборки не проверялись |
| G-11 | low | Нет CODE_OF_CONDUCT и SUPPORT | ✔ | открыто |
| G-12 | high | Не написаны модель угроз и числовые лимиты; нет плана fuzz | ✔ | частично: «Parser rules» |
| G-13 | medium | Tauri: CSP, capabilities, доступ UI к каталогам не спроектированы | ✔ | частично (0.1.15–0.1.19): строгий CSP в `tauri.conf.json`, права окна только диалоги открытия и сохранения, пути проверяются в `adv-session` (без `..`, дисков, обратных слэшей); запись файла только по пути из диалога, путь должен быть абсолютным; на Windows не проверено |
| G-14 | medium | Логотип и иконки сделаны автором через ИИ: авторские права на такие изображения неопределённы; на них могут быть элементы чужих знаков; «Allods» как торговая марка | ✔ | автор подтвердил происхождение; риск принят, остаётся |
| G-15 | medium | Нет файла NOTICE (нужен при первом порте кода MIT/Apache) | ✔ | закрыто: `NOTICE` есть в корне репозитория |
| G-23 | medium | FMOD Vorbis в FSB5: нужна таблица настроек по CRC | ✔ частично | свой декодер в 0.1.13 (проверен на 11 потоках против vgmstream); встроены все 161 настройка vgmstream (сверка с эталоном только по 5); 4-канальная музыка не проверена |
| G-16 | high | Вкладки планировочного документа были пустыми | ✔ | закрыто: заполнены и сохранены в docs/ (FORMATS-PLAN, CLI-AND-APP, SECURITY-AND-QUALITY, CORE-DESIGN, DEPENDENCIES, DECISIONS); вкладка «Решения» в онлайн-документе всё ещё пуста |
| G-17 | medium | Эскизы типов в «Репозиторий и ядро» не проверены компиляцией | ✔ | открыто (помечены «предложение») |
| G-18 | high | Не расшифрованы модели, материалы, БД V2; .loc v2, FSB5 и видео разобраны 2026-11-10 | ✔ | частично |
| G-19 | medium | Статус `verified` только у pak и .loc v1; texture, БД, media — `draft` по чужим описаниям | ✔ | открыто |
| G-20 | low | Роадмап в двух местах (`docs/ROADMAP.md` и документ) без единого источника истины | ✔ | решить |
| G-21 | high | Патч AODataViewer fixes-1 (C#) не компилировался (нет dotnet) | ✔ | ждёт ваш результат сборки |
| G-22 | medium | Репозиторий на GitHub не создан, ZIP не залит, push из песочницы невозможен | ✔ | ждёт вас |

## Подробности

**G-04.** Обновление 2026-11-11: на Windows с Rust 1.99.1 собралось и прошло, найденное исправлено в 0.1.4; статус GitHub Actions пока неизвестен. Историческая часть: до сегодняшнего прогона «проверено» означало «собралось у меня в контейнере». Сегодня прогнан полный набор (см. выше). Это Linux, Rust 1.97.0. На Windows нужно выполнить `cargo test --workspace` и `cd web && npm ci && npm test`, прислать вывод.

**G-05.** Добавлены `deny.toml` (разрешённые лицензии: MIT, Apache-2.0, BSD, ISC, Zlib, Unicode-3.0, MPL-2.0, CC0; запрещены неизвестные реестры и git-источники) и `.github/workflows/security.yml` (hygiene, `cargo deny`, `cargo audit`, `npm audit`, `npm audit signatures`, еженедельно). `cargo deny check` (0.20.2) прошёл: advisories, bans, licenses, sources ok; для этого в корневом `Cargo.toml` у `adv-core` указана версия. `cargo audit` и `npm audit` в песочнице не запускались. Версии инструментов проверены по crates.io: cargo-deny 0.20.2 (2026-07-09), cargo-audit 0.22.2 (2026-06-05). Если какая-то зависимость из плана не пройдёт список лицензий, решать вручную (symphonia MPL-2.0 в списке).

**G-06.** `rust-toolchain.toml` закрепляет ветку 1.99 (вышла в октябре 2026; 1.97.0 была от 2026-07-07). На 1.99 в песочнице не собиралось: проверки выше шли на 1.97.0. Обновление 2026-11-26: с 0.1.84 закреплена ветка 1.100; на rustc 1.100.0 в песочнице `cargo fmt --check`, `clippy -D warnings` и 298 тестов проходят, на Windows сборка пока не подтверждена. При первом запуске rustup скачает его сам. В песочнице без сети файл мешает, поэтому проверки шли с `RUSTUP_TOOLCHAIN=stable`.

**G-07.** С 0.1.0 версии Actions обновлены (см. D-017); `rust-cache@v2` и `rust-toolchain@stable` остаются, закрепление по SHA не сделано. Dependabot (уже включён для github-actions) предложит обновления; даты проверьте на странице релизов. Закрепление по SHA не сделано.

**G-12.** Нужно решить числа: максимум распакованного размера записи, коэффициент сжатия, глубина слоёв zlib, число записей в паке, длина пути, размер .loc целиком в памяти (наш максимум 71 577 688 байт). План fuzz: `cargo-fuzz` 0.13.2 (2026-06-09), цель на каждый читатель, когда он появится.

**G-14.** Автор сообщил, что логотип и иконки созданы им через ИИ-генератор. Это снимает вопрос «взято у издателя», но правовой статус таких изображений зависит от страны и условий сервиса. Рекомендация: проверить условия генератора, убедиться, что в картинках нет узнаваемых элементов логотипа игры, оставить в README пометку «unofficial fan project». Шрифт Allods.ttf в репозиторий не кладётся и в установщик не входит.

**G-18.** Образцы, которые нужны (имена и размеры, не содержимое для репозитория): список Packs, маленькие `.fsb`/`.bsb`, текстура `.bin` с записью из БД, `pack.bin` и версия клиента, `.xdb`, модель с текстурами, один `.ogv`.

## Что взято из пакета коллеги

| Из пакета | Как использовано |
|---|---|
| Цикл «изучить, контракт, план, разрешение, выполнение, проверка, отчёт» | `CLAUDE.md`, `docs/engineering/WORKFLOW.md` |
| Классы риска R0–R4, метки VERIFIED / NOT VERIFIED | `WORKFLOW.md`, шаблон `FINAL_REPORT.md` |
| Шаблоны TASK_CONTRACT, ADR, FINAL_REPORT | `docs/engineering/templates/` |
| settings.json с deny/ask/allow | `.claude/settings.json`, переписан под cargo и npm |
| Хук-охранник | `scripts/guard.mjs` на Node, с тестами |
| Три read-only агента и пять навыков | `.claude/agents/`, `.claude/skills/`, переписаны под парсеры; добавлен навык `format-note` |
| Правила безопасности, лицензий | `.claude/rules/` с областью по путям |

**Не взято:** деньги и даты, БД и миграции, сетевые повторы, идемпотентность, прод-деплой. В нашем проекте их нет.

## Дефекты самого пакета

| # | Дефект | Проверка |
|---|---|---|
| P1 | Охранник пропускает `rm -fr`, `rm -r -f`, `git push -f`, `curl … \| sudo bash`, `type .env`, `Get-Content .env` (все дали код 0) | ✔ запущено |
| P2 | Хук вызывает `python3`; на типичной Windows его нет, а ошибка запуска хука не блокирует команду | ○ |
| P3 | `PACK_MANIFEST.json` говорит 49 файлов, в архиве 34 | ✔ |
| P4 | `TOOL_POLICY.yaml` ничем не читается, реально действует только `settings.json` | ✔ |
| P5 | Файлы `rules/*.md` — строки-отсылки без областей по путям | ✔ |
| P6 | Пакет про веб, SQL и деньги; про бинарные форматы, лицензии и игровые данные ничего нет | ✔ |

## Что взято из das-forge-core (безопасность и т. п.)

| Из ядра | Для нас |
|---|---|
| `SECURITY.md`: сроки, область, safe harbour | добавлен `SECURITY.md` |
| Workflow `security.yml`: аудит зависимостей, lock-проверка | `security.yml`: cargo deny/audit, npm audit |
| Защита загрузок: архивы-бомбы, перекодирование, имена не от клиента | правила парсеров: лимиты распаковки, запрет `..` и абсолютных путей |
| Строгий CSP, `Clear-Site-Data`, нулевое доверие клиент–сервер | CSP и capabilities Tauri, строгие схемы IPC (G-13) |
| Цепочка хешей аудита | предложение: `manifest.json` с SHA-256 для распаковки и сборки, команда `adv verify` |
| SBOM и provenance при выпуске, `release-check.mjs` | G-10: `cargo-cyclonedx` 0.5.10 (2026-11-06), скрипт проверки версий |
| Таблица зависимостей и дат (`deps-table.mjs`) | предложение: перенести мой `dates.mjs` в `scripts/` |
| Аудиты `audit-findings`, `maturity-audit`, `roadmap-gaps` | этот файл; позже сверка с ROADMAP по вехам |
| CODEOWNERS, шаблоны PR и issue | добавлены |
| CODE_OF_CONDUCT, SUPPORT | G-11 |

Серверные части ядра (пароли, сессии, TOTP, CSRF, rate-limit, резервные копии БД) для офлайн-программы не нужны.

**G-08.** С 0.1.7 `adv db` читает контейнер базы ресурсов V2 x64 (проверено на pack.rus.bin, Maps_ZoneContested4.bin и главной pack.bin: 519 ресурсов, 1498 структур, 309 паков). С 0.1.8 тип корневого объекта определяется: это запись таблицы правок с адресом = dbId, видом 0 и битом «external», значение которой есть индекс в списке структур (проверено: MapRegion, MapResource, Texture, LocalizedResources). Записи вида 3 (Generic) хранят смещения внутри образа. Образ данных (чанк 3) по-прежнему не декодируется: для нашей 64-битной версии нет готовых моделей структур, раскладку полей нужно строить по types.xml. Код из референса (MIT, paulus-allods/allodsonlineeditortools) не переносился, использовано только описание формата; NOTICE не нужен. Не запускалось на Windows.

## Bugs reported 2026-12-02 (file `БАГИ.zip` with a Word document and the sample files)

Samples are not in the repository (game data); the maintainer has them: `Music_StartZones.fsb`, `Music_Zone.fsb`, `Music_Ingame.fsb`, `WormUnderground.bsb`, `MountHorseMechanic.bsb`, `client.version`, `Bank1.0.zip`, `Bank5.0.zip`.

| # | Client | What fails | Message in the app | State |
|---|---|---|---|---|
| 1 | 5.0 | music banks `SFX_Music.Mini.pak/.../Music_StartZones.fsb` (stream `Conquer_adaptive`), `Music_Zone.fsb`, and `SFX_Music.p1.pak/.../Music_Ingame.fsb` do not play | `invalid format: celt: only mono and stereo are supported` | fixed in 0.1.93: 6-channel CELT is decoded as three stereo decoders (checked against the stereo `Conquer_high`); `Music_Zone.fsb` was not decoded (damaged upload) |
| 2 | 5.0.02 | `SFX_Placeholder.p0.pak/.../Bank.bsb` | `unsupported: the PCM 16-bit codec (FSB5 mode 2) is not supported yet; the bank can still be saved as a file` | fixed in 0.1.93: PCM 16-bit decoded (`Bank.bsb` of 5.0) |
| 3 | 5.0 | `SFX_Creatures.p28.pak/.../WormUnderground.bsb`, `SFX_Creatures.p36.pak/.../MountHorseMechanic.bsb` | `unsupported: the IMA ADPCM codec (FSB5 mode 7) is not supported yet` | fixed in 0.1.93: the FSB4 block layout; checked against the Vorbis version of the same sounds in client 7.0 (correlation 0.96 to 0.998) |
| 4 | 5.0 | `client.version` (50 KB) is not read | status bar | fixed in 0.1.93 (list of files); 0.1.95: the record holds the packed size and the MD5 of the file (17 of 17 checked); the 29 header bytes are not understood |
| 5 | 1.0.02 | "Game version unknown"; the text of `game.version` is garbled (an encoding problem) | status bar | fixed in 0.1.93: `ver3` is read (`1.0.02.8`); the text noise is gone (the file is shown as a listing) |
| 6 | 1.0.02 | `Bank.bsb` cannot be read | (see the document, screenshot) | fixed in 0.1.93: three FSB4 headers that share the data of the bank (draft, see `fsb4.md`) |

All six were handled in 0.1.93 (see `CHANGELOG.md`, which says what was and was not verified).
