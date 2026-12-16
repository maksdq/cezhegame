# CezheGame

[![Latest Release](https://img.shields.io/github/v/release/maksdq/cezhegame?label=Release&color=9146ff)](https://github.com/maksdq/cezhegame/releases/latest)
[![Build Status](https://img.shields.io/github/actions/workflow/status/maksdq/cezhegame/build-and-release.yml?branch=main&label=Build)](https://github.com/maksdq/cezhegame/actions)
[![Platform](https://img.shields.io/badge/Platform-Windows%2010%20%2F%2011-0078D4)](https://github.com/maksdq/cezhegame/releases/latest)
[![Language](https://img.shields.io/badge/Built%20with-Rust-dea584)](https://www.rust-lang.org/)

**CezheGame** — швидка та легка фонова утиліта для стрімерів на Windows, написана на **Rust**. Програма працює у системному треї, відстежує запущені ігри та автоматично перемикає категорію стріму на **Twitch**.

[**Завантажити останню версію (`cezhegame.exe`)**](https://github.com/maksdq/cezhegame/releases/latest/download/cezhegame.exe)

---

## Можливості

- **Надлегке нативне ядро (Rust + Win32 API):**
  - Споживає лише **~8 МБ оперативної пам'яті** у фоновому режимі та **0% CPU** під час гри.
  - Один автономний виконуваний файл `cezhegame.exe` (~4.9 МБ) без зовнішніх залежностей чи інсталяторів.
  - Нативні вікна відкриваються миттєво (**~10 мс**) прямо над панеллю завдань Windows.
- **Автоматичне розпізнавання ігор:**
  - Вбудована база на **310+ актуальних ігор** (*Counter-Strike 2*, *Dota 2*, *S.T.A.L.K.E.R. 2*, *Deadlock*, *VALORANT*, *Marvel Rivals*, *Path of Exile 2*, *Kingdom Come: Deliverance II*, *GTA V*, *Minecraft*, *Balatro* тощо).
  - Якщо запущено нову невідому гру — програма показує компактне вікно з пошуком категорії Twitch та запам'ятовує вибір в 1 клік.
  - Під час перемикання вікон (`Alt+Tab` у браузер, OBS чи Discord) активна категорія гри зберігається, доки процес гри запущений.
- **Розумний фільтр винятків (350+ базових програм):**
  - Автоматично ігнорує системні процеси `C:\Windows\*`, браузери, месенджери (Telegram, Discord), програми для стрімінгу (OBS Studio, Streamlabs, Stream Deck, Voicemeeter, NVIDIA Overlay), лаунчери (Steam, Epic Games, Battle.net, Riot Client) та IDE.
  - Можливість додавати та редагувати власні правила зіставлення й винятки через інтерфейс.
- **Інформативний системний трей:**
  - **Біла / чорна іконка** — режим очікування (автоматично адаптується під темну або світлу тему Windows).
  - **Зелена іконка** — активну гру розпізнано, категорію на Twitch синхронізовано.
  - **Жовта іконка** — виявлено новий невідомий процес.
  - Лівий клік по іконці миттєво відкриває вікно налаштувань, правий клік — контекстне меню швидких дій.
- **Повернення дефолтної категорії:**
  - Опціональне автоматичне повернення категорії за замовчуванням (наприклад, `Just Chatting`) після закриття гри або під час виходу з програми.
- **Автоматичні оновлення з GitHub:**
  - Програма автоматично перевіряє нові релізи у цьому репозиторії, завантажує оновлення з перевіркою контрольної суми **SHA-256**, замінює `.exe` на місці та перезапускається.

---

## Встановлення та запуск

1. Завантажте [`cezhegame.exe`](https://github.com/maksdq/cezhegame/releases/latest/download/cezhegame.exe) та покладіть його у зручну папку користувача (наприклад, `D:\Programs\CezheGame\` або на Робочий стіл — папка має бути доступною на запис для роботи автооновлень).
2. Запустіть `cezhegame.exe`.
3. При першому старті відкриється сторінка авторизації **Twitch OAuth** у браузері — підтвердіть підключення каналу.
4. Програма згорнеться у системний трей і почне автоматично синхронізувати категорію стріму.
5. За потреби увімкніть **«Запускати разом з Windows»** у меню трея або в розділі **Налаштування → Загальні**.

### Збереження даних
Усі користувацькі налаштування зберігаються локально в `%APPDATA%\cezhegame\`:
- `config.json` — параметри акаунта Twitch, авто-зміни, дефолтної категорії та автооновлень.
- `mappings.json` — власні правила відповідності `.exe` → категорія Twitch.
- `ignored.json` — власний список ігнорованих процесів.

---

## Автоматична публікація релізів (CI/CD)

Репозиторій налаштовано з GitHub Actions ([`.github/workflows/build-and-release.yml`](.github/workflows/build-and-release.yml)):
- Кожен `push` змін коду у гілку `main` автоматично компілює релізний `cezhegame.exe`, генерує `cezhegame.exe.sha256` та публікує новий **GitHub Release** (`vX.Y.Z`).
- Якщо версію в `Cargo.toml` не було змінено вручну, workflow автоматично збільшує patch-версію відносно останнього тегу (`v1.1.0` → `v1.1.1` → `v1.1.2`).
- Усі запущені клієнти CezheGame автоматично виявляють новий реліз (перевірка через 10 с після запуску та кожні 30 хв у фоні, або вручну через **«Перевірити оновлення...»**).

---

## Збірка з вихідного коду

### Вимоги
- Windows 10 / 11 (x64)
- Rust toolchain: `stable-x86_64-pc-windows-gnu`
- MinGW-w64 (`gcc`, `windres`, `dlltool` у `PATH`)

### Команди збірки
```powershell
cargo test --release
cargo build --release
```
Готовий виконуваний файл буде створено за шляхом `target/release/cezhegame.exe`.

---

## Структура проєкту

```text
├── .github/workflows/
│   └── build-and-release.yml  # Автоматична збірка та публікація GitHub Releases
├── assets/                    # Іконки програми та станів системного трея
├── src/
│   ├── main.rs                # Точка входу, цикл подій трея та координація потоків
│   ├── game_scanner.rs        # Win32-сканер активного вікна та перевірка процесів
│   ├── mappings.rs            # База 310+ ігор, 350+ винятків та користувацькі правила
│   ├── twitch_client.rs       # Клієнт Twitch Helix API та OAuth-авторизація
│   ├── tray.rs                # Системний трей Windows та контекстне меню
│   ├── ui.rs                  # Нативний графічний інтерфейс (egui / eframe)
│   ├── updater.rs             # Клієнт автооновлень із GitHub Releases + SHA-256
│   ├── server.rs              # Локальний OAuth callback-сервер (127.0.0.1:17543)
│   └── platform_utils.rs      # Автозапуск у реєстрі та визначення теми Windows
├── app.rc                     # Win32-ресурс іконки виконуваного файлу
├── build.rs                   # Вбудовування logo.ico у PE-бінарник під час компіляції
└── Cargo.toml                 # Конфігурація пакета та залежностей Rust
```
