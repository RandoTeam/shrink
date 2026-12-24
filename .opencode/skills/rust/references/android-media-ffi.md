# Медиа-пайплайны и FFI на Android

## Паттерн управления внешним ffmpeg (если выбран CLI-путь)

- Запуск без shell: `std::process::Command::new(bin).args([...])`, не склеивайте строку.
- Аргументы:
  `-hide_banner -nostdin -y -progress pipe:1 -nostats -i <input> <filters> -c:v libsvtav1 -preset 6 -crf 28 -svtav1-params film-grain=12:film-grain-denoise=0 -pix_fmt yuv420p10le -c:a copy -movflags +faststart <output>`
- Прогресс: читайте `out_time_us`/`frame`/`fps`/`speed` из stdout-`pipe:1`, stderr — в отдельный поток (кольцевой буфер ограниченного размера, иначе дедлок).
- Отмена: `tokio::select!`/отдельный поток, `child.kill()` + `wait()`, удаление `.part`-файла.
- Таймауты и проверка кода выхода; ошибка включает хвост stderr (не весь лог).
- Безопасные аргументы: конвертируйте параметры в числа/enum; имена файлов не подставляйте в фильтры без экранирования (`\'`, `:`).
- Проверка результата: повторный `ffprobe`-эквивалент или декодирование заголовка; сверяйте кодек/размер/длительность/потоки.

## Нативные кодеки

- SVT-AV1: `-c:v libsvtav1 -preset <0..13> -crf <0..63>` или `-b:v` для target-bitrate; `-svtav1-params key=value:...` (`film-grain`, `film-grain-denoise`, `tune`, `enable-tf`, `lookahead`, `tile-columns`).
- libaom: `-c:v libaom-av1 -cpu-used 4 -crf 28 -b:v 0`, `-row-mt 1`.
- libjxl: `-c:v libjxl -distance 1.0 -effort 7` (`distance 0` — lossless, модульный режим при необходимости).
- AVIF: `-c:v libaom-av1` или `libsvtav1` + AVIF-муксер (`-f avif`), для статичного изображения использовать `-frames:v 1`; проверять, что контейнер принял пиксельный формат.
- WebP: `-c:v libwebp -quality <0..100>`; HEIC/HEIF — libheif/x265 только при LGPL/GPL-совместимости (в проекте без GPL — проверять доступность энкодера).
- 10-бит: `-pix_fmt yuv420p10le` для AV1; сохраняйте цветовые теги (`-color_primaries`, `-color_trc`, `-colorspace`, `-color_range`), HDR-метаданные через `-map_metadata`/`-c copy` где возможно.
- Фильтры: `nlmeans=s=1.5:p=7:r=15` (медленно), `hqdn3d`, `unsharp=5:5:0.8:5:5:0`, `deband=1thr=0.008`, `noise`; порядок: denoise → deband → sharpen → grain synthesis.
- Аудио: `-c:a copy` при совместимости контейнера, иначе `libopus -b:a <kbps>`/`aac -b:a`; многодорожечность — `-map 0:a?`, субтитры `-map 0:s? -c:s copy`.

## Android-специфика

- Долгая конвертация — foreground service с реальным прогрессом; wakelock; ограничение параллелизма по CPU/термике; «только на зарядке».
- Ввод/вывод через URI: либо открывайте `ParcelFileDescriptor` и передавайте дескриптор/`/proc/self/fd/N`, либо стагинг в app-cache и атомарная публикация через MediaStore `IS_PENDING`/SAF.
- Никогда не удаляйте исходник до post-probe результата и явного подтверждения пользователя.
- Для Android 15+/17 — проверять 16 КБ-выравнивание всех `.so` и не исполнять бинарники из app-home (только nativeLibraryDir, и только после теста).
