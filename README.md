# WiRusto

Набор приложений на Rust для Windows 10 и 11 x64.

## Приложения

- `explorer` — файловый менеджер.
- `Taskmgr` — диспетчер задач.
- `Cmd` — CMD и общая библиотека команд.
- `PowerShell` — отдельная сборка PowerShell на библиотеке `Cmd`.
- `Loader` — установщик, обновление и запуск приложений.
- `shared` — общие интерфейсные компоненты.

## Скачать

[WiRusto Setup 0.2.4](https://github.com/SK3DCODER/WiRusto/releases/download/v0.2.4-preview.1/WiRusto-Setup-x64.exe)

## Сборка

Для сборки нужен Rust stable. У каждой программы свой `Cargo.toml`. Инструкция по сборке установщика и его компонентов — в [`Loader/README.md`](Loader/README.md).
