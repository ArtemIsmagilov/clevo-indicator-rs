Clevo Fan Control Indicator for Linux — Rust port
=================================================

Rust-переписывание [clevo-indicator](https://github.com/SkyLandTW/clevo-indicator):
индикатор в трее Linux (Ubuntu/Debian, Fedora и Arch Linux) для управления
вентиляторами ноутбуков Clevo через Embedded Controller (EC).

Программа показывает температуру CPU и текущий duty вентиляторов в подписи
индикатора и позволяет переключаться между автоматическим и ручным режимом
через меню.

Возможности:

* отдельный процесс-воркер для доступа к EC (работает от root);
* UI-процесс работает от имени desktop-пользователя;
* обмен состоянием через `mmap(MAP_SHARED | MAP_ANONYMOUS)`;
* тот же агрессивный алгоритм авто-регулировки (держим температуру ниже ~60 °C);
* поддержка двух вентиляторов (Clevo NH55RDQ и подобные);
* GTK3 + Ayatana AppIndicator, стандартная иконка `media-optical` и текстовый
  label с температурой и текущим duty.

Современная реализация
----------------------

* `unsafe` изолирован в трёх модулях и занимает 10 небольших блоков:
  `ec.rs` (порты и `ioperm`), `shared.rs` (`mmap`) и `process.rs` (`fork`);
* весь UI, меню, CLI, обработка ошибок, сигналы и супервизия процессов —
  безопасный Rust;
* вместо ручного `libc::signal` используются `signal-hook` (воркер) и
  self-pipe + GLib fd source (UI), без периодического опроса сигналов;
* вместо `usleep` и самодельных кодов возврата — `std::thread::sleep`,
  `Result` и типизированные ошибки `thiserror`;
* вместо `printf` для диагностики — `log` + `env_logger`
  (уровень задаётся через `RUST_LOG`, по умолчанию `info`);
* проверка живости воркера идёт через `waitpid(WNOHANG)` в таймере GLib,
  без обработчика `SIGCHLD`; воркер дополнительно получает `PDEATHSIG`;
* `fork`, `setuid`, `kill`, `waitpid`, `prctl` — через безопасные обёртки `nix`.

Логика управления
-----------------

* пункт меню «Set FAN to 0%» выставляет ручные 0 %, а не включает AUTO;
* «нет изменений» и «выставить 0 %» различаются, поэтому авто-кривая может
  опустить duty до 0 %;
* после переключения AUTO → ручной режим выбранное значение записывается
  заново, даже если совпадает с последним ручным значением до AUTO.

Безопасность
------------

* в режиме индикатора EC открывается **только в воркере**: UI-процесс
  никогда не вызывает `ioperm(2)`, поэтому после сброса привилегий у него нет
  доступа к портам EC;
* `modprobe` вызывается по абсолютному пути с `env_clear()`, фиксированным
  системным `PATH` и `cwd=/`: `PATH`, `LD_PRELOAD` и `MODPROBE_OPTIONS` из
  окружения пользователя не могут подменить привилегированный процесс;
* если `ec_sys` недоступен (например, в ядре Fedora
  `CONFIG_ACPI_EC_DEBUGFS` не включён), воркер читает те же регистры EC
  напрямую через порты; запись duty всегда идёт через порты;
* воркер сохраняет реальный UID пользователя и использует только effective
  root, необходимый для debugfs и портов;
* проверка единственного экземпляра срабатывает уже на один чужой процесс
  `clevo-indicator`, поэтому два индикатора не могут одновременно управлять
  EC;
* значения duty, приходящие из общей памяти, проверяются на диапазон `0..=100`,
  а номер вентилятора — на допустимые значения 1 или 2;

Нагрузка и память
-----------------

* воркер читает только 3 нужных регистра EC: через позиционное чтение
  (`pread`) в `ec_sys` debugfs или через порты в fallback-режиме, а не весь
  256-байтовый регион;
* UI обновляет label только при изменении текста, не создавая лишнего
  D-Bus-трафика;
* в меню нет цикла сильных ссылок (`Rc`): используется `WeakRef`, поэтому
  виджеты освобождаются при уничтожении индикатора;
* общая память — один `mmap` на 4 КиБ на всё время жизни процесса;
* в установившемся режиме UI использует два таймера по 500 мс (обновление
  индикатора и проверка живости воркера), воркер опрашивает EC раз в 200 мс;
  обработка сигналов событийная (self-pipe), без периодического опроса
  сигналов.

Зависимости
-----------

Ubuntu/Debian:

```shell
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
sudo apt-get install build-essential pkg-config libgtk-3-dev libayatana-appindicator3-dev
```

Fedora:

```shell
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
sudo dnf install gcc pkgconf-pkg-config gtk3-devel libayatana-appindicator-gtk3-devel
```

Arch Linux:

```shell
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
sudo pacman -S --needed base-devel pkgconf gtk3 libayatana-appindicator
```

`base-devel` в Arch устанавливается группой пакетов; `pkgconf` обычно уже
входит в неё. Пакет `libayatana-appindicator` даёт
`ayatana-appindicator3-0.1.pc`, который нужен для сборки.

В Fedora и Arch (GNOME) также понадобится расширение GNOME для индикаторов в
трее. Установите и включите его:

```shell
# Fedora
sudo dnf install gnome-shell-extension-appindicator
# Arch Linux
sudo pacman -S --needed gnome-shell-extension-appindicator

# включить расширение (UUID одинаковый в обоих дистрибутивах)
gnome-extensions enable appindicatorsupport@rgcjonas.gmail.com

# проверить, что оно включено
gnome-extensions list --enabled | grep appindicatorsupport
```

То же самое можно сделать в графическом приложении «Расширения» (Extensions),
включив переключатель «AppIndicator and KStatusNotifierItem Support».

Если команда `gnome-extensions` пишет, что расширение не найдено или не
включилось:

* перезайдите в сеанс GNOME (выйти из системы и войти снова) — в сеансе
  Wayland перезапуск оболочки через `Alt+F2` → `r` недоступен;
* убедитесь, что пользовательские расширения не отключены:
  `gsettings get org.gnome.shell disable-user-extensions` должно вернуть
  `false`, иначе выполните
  `gsettings set org.gnome.shell disable-user-extensions false`;
* посмотрите состояние расширения:
  `gnome-extensions info appindicatorsupport@rgcjonas.gmail.com`.
  Если расширение помечено как несовместимое с версией GNOME, обновите
  пакет (`sudo dnf upgrade gnome-shell-extension-appindicator` в Fedora,
  `sudo pacman -Syu` в Arch) или установите актуальную версию AppIndicator
  and KStatusNotifierItem Support с extensions.gnome.org.

Установка (setuid-root)
-----------------------

Программа должна иметь setuid-бит root, но запускаться из-под обычного
пользователя: root не может показывать индикатор в трее, а обычный
пользователь не имеет доступа к I/O-портам EC.

```shell
git clone https://github.com/ArtemIsmagilov/clevo-indicator-rs.git
cd clevo-indicator-rs/
make install
```

`make install` даёт бинарнику setuid-root и группу вызывающего пользователя
(через `SUDO_USER`/`USER`), поэтому установка работает в Ubuntu, Fedora и Arch.
Группу можно задать явно, например `make install INSTALL_GROUP=wheel`. Если
вместо `sudo` используется другая утилита, её можно указать через
`make install SUDO=doas`.

Удалить установленный бинарник:

```shell
make uninstall
```

`make clean` удаляет только артефакты сборки (`target/`), установленный
бинарник он не трогает.

> Проверка единственного экземпляра работает по имени процесса
> `clevo-indicator`; второй экземпляр не запустится и покажет сообщение.

Использование
-------------

```shell
clevo-indicator-rs            # индикатор в трее
clevo-indicator-rs -?         # справка
clevo-indicator-rs 60         # вручную выставить 60 % (0..100) обоим вентиляторам
clevo-indicator-rs 60 cpu     # вручную выставить 60 % только вентилятору CPU
clevo-indicator-rs 60 gpu     # вручную выставить 60 % только вентилятору GPU
```

Вентилятор CPU — это EC fan 1 (`FAN`), вентилятор GPU — fan 2 (`FA2`).
Без аргумента `cpu`/`gpu` значение применяется к обоим вентиляторам.

Без графической сессии (`DISPLAY` и `WAYLAND_DISPLAY` не заданы, например, по
SSH) программа просто выводит показания датчиков:

```
Dump fan information
  FAN Duty: 0%
  FA2 Duty: 0%
  FAN RPMs: 0 RPM
  FA2 RPMs: 0 RPM
  CPU Temp: 45°C
  GPU Temp: 40°C
```

Предупреждения
--------------

* Не используйте другие программы, которые обращаются к EC через `inb`/`outb`,
  одновременно с этим индикатором.
* Не убивайте процесс через `kill -9` без крайней необходимости: программа
  перехватывает остальные сигналы, чтобы не прервать последовательность команд
  EC на середине.
* Изменение оборотов вступает в силу через 1–2 секунды.

Структура проекта
-----------------

| Файл | Назначение |
| --- | --- |
| `src/main.rs` | разбор аргументов, проверка копий, `fork`, супервизия воркера |
| `src/ec.rs` | `ioperm`, `in`/`out`, запись duty, авто-кривая (`unsafe` изолирован) |
| `src/shared.rs` | общая память между процессами (`unsafe` изолирован) |
| `src/process.rs` | обёртки `fork`, `setuid`, `kill`, `waitpid`, `prctl` (`unsafe` изолирован) |
| `src/signals.rs` | флаг завершения воркера и self-pipe для UI через `signal-hook` |
| `src/worker.rs` | процесс-воркер: чтение датчиков (debugfs или порты), запись вентиляторов |
| `src/ui.rs` | GTK3 + Ayatana AppIndicator индикатор и меню (без `unsafe`) |

Лицензия
--------

Unlicense (public domain), как и у оригинального проекта. Автор оригинальной
C-версии — AqD <iiiaqd@gmail.com>; алгоритм fan control основан на работе
Jonas Diemer.
