<p align="center"><img src="docs/assets/logo.png" alt="Allods Data Viewer" width="320"></p>

# Allods Data Viewer

Открытый просмотрщик, распаковщик и конвертер ресурсов клиента игры Allods Online:
архивы, локализация, текстуры, звук, видео, PDF, документы Office и модели.

> Ранняя разработка. Что работает: [docs/STATUS.md](docs/STATUS.md). План: [docs/ROADMAP.md](docs/ROADMAP.md). Что менялось: [docs/CHANGELOG.md](docs/CHANGELOG.md). Поддерживаемые версии клиента: [docs/SUPPORTED-VERSIONS.md](docs/SUPPORTED-VERSIONS.md).

## Цели

- Читать архивы и ресурсы игры, ничего в них не меняя.
- Консольная утилита: список файлов, поиск, распаковка.
- Текстуры в PNG, модели в glTF.
- Настольное приложение (Tauri) с деревом файлов и 3D-просмотром, тот же интерфейс работает в браузере.
- Windows и Linux.

## Устройство

| Путь | Что это |
|---|---|
| `crates/core` | библиотека на Rust с разбором форматов, без интерфейса |
| `crates/cli` | консольная утилита `adv` |
| `crates/session` | виртуальная файловая система над папкой игры и её `.pak`, используется приложением |
| `crates/desktop` | настольное приложение (Tauri 2), тонкая оболочка над `session`; кода форматов в нём нет |
| `web/` | интерфейс на TypeScript (Vite, Three.js), показывается в окне Tauri |
| `scripts/` | `ci/` проверки репозитория, версии и лицензий; `dev/` помощники разработчика; `local/` скрипты для вашей машины (`.ps1` для Windows и `.sh`): проверки, запуск окна, тесты на реальных паках, отчёты о клиенте |
| `docs/` | карта в `docs/README.md`: план, состояние, руководства (установка, проверка сборки, образцы), описание форматов, решения, ссылки, журнал изменений |

## Установка и сборка

Пошаговые инструкции для тех, кто не программирует (Windows с PowerShell, Linux с системными пакетами, решение проблем):
[docs/guide/install.ru.md](docs/guide/install.ru.md) на русском и [docs/guide/install.md](docs/guide/install.md) на английском.
Коротко, когда установлены Rust 1.101.0 (версию фиксирует `rust-toolchain.toml`), Node.js 26 или новее и, в Windows, Microsoft C++ Build Tools (в Linux пакеты WebKitGTK 4.1):

```
bash ./scripts/local/run-app.sh        # Linux; в Windows: scripts\local\run-app.ps1
```

Скрипт выполняет `npm ci`, собирает веб-интерфейс и запускает окно. Как проверить собранную версию:
[docs/guide/verify-a-build.md](docs/guide/verify-a-build.md). Как пользоваться окном: [docs/guide/interface.md](docs/guide/interface.md).

## Разработка и тесты

Нужны [Rust](https://rustup.rs) (stable, 1.101.0 или новее) и [Node.js](https://nodejs.org) 26 или новее (LTS).
В Windows для Rust также нужны Microsoft C++ Build Tools.

```
cargo test --workspace
cargo run -p adv-cli

cd web
npm install
npm test
npm run build
```

## Участники

Список в [CONTRIBUTORS.md](CONTRIBUTORS.md). Вклад приветствуется, правила в [CONTRIBUTING.md](CONTRIBUTING.md).

## Правовая часть

Проект независимый и не связан с разработчиками и издателями игры. В репозитории нет
ресурсов игры и не будет, тестовые данные создаются прямо в тестах. Названия игры и
компаний принадлежат их владельцам.

Описания форматов получены из собственного анализа файлов и из проектов, перечисленных в
[docs/REFERENCES.md](docs/REFERENCES.md). Код проектов, чья лицензия это запрещает, не копируется,
правила в [CONTRIBUTING.md](CONTRIBUTING.md). «Allods Online» — товарный знак его владельцев;
название используется только чтобы указать, с какой игрой работает программа.

Лицензия [MIT](LICENSE).
