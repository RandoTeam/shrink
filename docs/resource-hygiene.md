# Гигиена ресурсов ПК и процесса приёмки (шаг 50)

## Правила

- Эмулятор проекта — только AVD `shrink_api37`, запускается/останавливается скриптами
  `scripts/emulator-up.sh`/`scripts/emulator-down.sh` по state-файлу
  `.runtime/project-emulator.json` (`{avd, serial, pid, started_at}`). Скрипты никогда не
  используют `pkill`/`killall`/`adb kill-server` и не трогают чужие AVD/процессы;
  `emulator-up.sh` проверяет, что новый serial принадлежит именно `shrink_api37`.
- Все adb-вызовы ограничены `timeout`, загрузка — общим дедлайном; при сбое старта
  чистится только процесс, запущенный скриптом.
- `scripts/check-resources.sh` показывает собственные и посторонние эмуляторы/Blender;
  с `--expect-none` возвращает 0 только если нет собственного эмулятора `shrink_api37`,
  собственного Blender с `build_icon.py`/`shrink_icon` и state-файла.
- Blender для иконки запускается только headless:
  `blender --background --python-exit-code 1 --python design/icon/build_icon.py`, затем
  `python3 design/icon/verify.py` → `ICON OK`; после завершения Blender не остаётся
  в фоне (проверяется `check-resources.sh`).
- `scripts/verify-all.sh` ставит trap на `EXIT`/`INT`/`TERM`: при любом исходе выгружает
  собственный эмулятор (`emulator-down.sh`), останавливает свой Gradle daemon
  (`./gradlew --stop`) и пишет `build/verification-report/status.txt` (`PASS`/`FAIL`).
  Логи шагов — в `build/verification-report/logs/`.
- Перед завершением работы: `bash scripts/check-resources.sh --expect-none` → `RESOURCES OK`;
  Gradle daemon остановлен; `/tmp/opencode` содержит только собственные логи/временные
  копии; чужие процессы/каталоги не трогаются.

## Проверка

```bash
bash scripts/emulator-up.sh
bash scripts/emulator-down.sh
bash scripts/check-resources.sh --expect-none
blender --background --python-exit-code 1 --python design/icon/build_icon.py && python3 design/icon/verify.py
! ps -eo args= | grep -E 'blender.*(build_icon|shrink_icon)' | grep -v grep
```

`verify-all.sh` оформляет итоговый отчёт `build/verification-report/status.txt`,
`summary.txt` и `logs/*.log`; после его успешного завершения state-файл эмулятора удалён
и `check-resources.sh --expect-none` печатает `RESOURCES OK`.

## Ограничения

- Скрипты не управляют хостовыми Gradle/Android Studio/Blender других пользователей и
  не удаляют их файлы; очистка ограничена собственными процессами проекта и временными
  каталогами, созданными этим проектом.
- Pre-existing тестовые артефакты в корне репозитория (`attach.mkv`, `cover*`, `hdr10*`,
  `spher_test.mp4` и т.п.) не удалялись автоматически, чтобы не потерять пользовательские
  данные; их можно удалить вручную после проверки.
