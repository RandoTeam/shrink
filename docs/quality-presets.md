# Пресеты качества и бенчмарк (шаг 17)

Источники истины:
- таблицы кандидатов/пресетов — `core/crates/shrink-core/src/quality.rs`;
- параметры и пороги прогона — `scripts/quality-bench.toml`;
- скрипт прогона — `scripts/quality-bench.sh` (host FFmpeg, синтетический корпус, реальные кодирования);
- фактический отчёт с числами и A/B-листами — [`docs/quality-report.md`](quality-report.md) (генерируется скриптом при каждом запуске; JSON — `build/quality-report/metrics.json`, листы — `build/quality-report/sheets/*.png`).

## Фото-пресеты приложения

| Пресет (`PhotoPresetId`) | Кодек | Параметры | Примечание |
|---|---|---|---|
| `ModernJxl` | JPEG XL (`libjxl`) | quality 90, effort 7, distance 1.0 | основной современный пресет |
| `LosslessJxl` | JPEG XL (`libjxl`) | distance 0 (lossless), effort 7 | без потерь |
| `ModernAvif` | AVIF (`libaom-av1`) | quality 82 → CRF 18, effort 6 → cpu-used 3, yuv420p | совместимость |
| `LegacyWebp` | WebP (`libwebp`) | quality 85, compression_level 4 | старые форматы |
| `LegacyJpeg` | JPEG (`mjpeg`) | quality 88 → qscale 5, yuvj420p | максимальная совместимость |
| `LegacyPng` | PNG | lossless, compression_level 6 | без потерь |
| `hevc_ref` (только бенчмарк) | HEVC (`libx265`) | CRF 28, ultrafast | **host-эталон**; в приложении HEVC/HEIC-кодирование `Unsupported` (шаг 11.2) |

## Видео-пресеты приложения

| Пресет (`VideoPresetId`) | Энкодер | Контейнер | preset | CRF | Битность | Film grain | denoise | sharpen | deband |
|---|---|---|---:|---:|---:|---:|---:|---:|---|
| `FilmArchive` «Плёночный архив» | SVT-AV1 (`libsvtav1`) | MP4 | 5 | 24 | 10-бит (`yuv420p10le`) | 12 (denoise=0) | nlmeans 1 | unsharp 1 | да |
| `Balanced` «Баланс» | SVT-AV1 | MP4 | 6 | 28 | 10-бит | 8 | nlmeans 1 | unsharp 1 | нет |
| `MaxCompression` «Максимум сжатия» | SVT-AV1 | MKV | 7 | 34 | 10-бит | 6 | nlmeans 2 | unsharp 1 | да |
| `Custom` «Пользовательский» | SVT-AV1 | MP4 | 6 | 28 | 10-бит | 0 | нет | нет | нет |
| `hevc_ref` (только бенчмарк) | HEVC (`libx265`) | MP4 | ultrafast | 28 | 10-бит | 0 | нет | нет | нет |

Пресеты видео не меняют CRF/качество в зависимости от SoC (шаг 22); аудио в бенчмарке отключено (`-an`), так как метрики качества считаются по видео. `hevc_ref` — только host-эталон для сравнения; в поставке видео кодируется только в AV1.

## Корпус и методика

Корпус генерируется скриптом из `lavfi` (host-FFmpeg, поставка не нуждается в фикстурах):

- **Фото** (`640×480`, кроме large): `sharp` — фрактал Mandelbrot (резкие детали), `noise` — Mandelbrot + шум, `large` — Mandelbrot `1280×960`, `hdr10` — 16-битный PNG (`rgb48le`).
- **Видео** (`320×240`, 1 с): `sharp` (testsrc2 24 fps), `grain` (testsrc2 + временной шум), `animation` (8 fps), `dark` (тёмная сцена `eq`), `hdr10` (H.264 10-бит `yuv420p10le` с тегами `bt2020/smpte2084`).

Метрики для каждой пары «исходник → кандидат»:

- **SSIM и PSNR** — фильтрами FFmpeg `ssim`/`psnr` (декодирование реального результата). Для фото обе стороны нормализуются в `rgb24`, чтобы сравнивать JXL (декодируется в RGB) и YUV-кодеки в одном пространстве; для видео сравниваются нативные `yuv420p`/`yuv420p10le`.
- **VMAF** — только если в host FFmpeg присутствует фильтр `libvmaf`; в текущей host-сборке его нет, поэтому в отчёте честно `SKIPPED`, порог `vmaf_required=false`.
- **Размер** файла и доля от исходника; **A/B-лист** первого кадра (слева исходник, справа кандидат) в `build/quality-report/sheets/`.

Пороги зафиксированы в `scripts/quality-bench.toml` (значения baseline по реальным замерам на host-корпусе, см. `docs/quality-report.md`):

| Порог | Значение | Смысл |
|---|---:|---|
| `photo_min_ssim` | 0.78 | минимум SSIM для lossy-фото (RGB24) |
| `photo_min_psnr_db` | 24.0 | минимум PSNR для lossy-фото |
| `lossless_min_ssim` | 0.999 | lossless JXL/PNG |
| `lossless_min_psnr_db` | 45.0 | lossless JXL/PNG (`inf` проходит) |
| `video_min_ssim` | 0.75 | минимум SSIM для видео-пресетов (включая тяжёлый `max_compression` с зерном) |
| `video_min_psnr_db` | 27.0 | минимум PSNR для видео-пресетов |
| `vmaf_min` | 70.0 | применяется только при наличии `libvmaf` (`vmaf_required=false`) |

## Запуск и результат

```bash
bash scripts/quality-bench.sh
```

Скрипт проверяет наличие host-FFmpeg и обязательных энкодеров/фильтров, кодирует 4 фото-кейса × 7 кандидатов и 5 видео-кейсов × 5 пресетов, считает SSIM/PSNR/VMAF (если есть), пишет `docs/quality-report.md`, `build/quality-report/metrics.json` и A/B-листы, завершается `exit 0` только если все замеры прошли пороги. Отсутствие `libvmaf` при `vmaf_required=false` фиксируется как `SKIPPED` и не имитируется.

## Честные ограничения

- Корпус синтетический (не фотографии реальных сцен); он проверяет регрессии кодеков/пресетов и пороги, а не абсолютное визуальное качество на пользовательских файлах.
- Пресеты с фильтрами (`nlmeans`/`deband`/`unsharp`/`film grain`) по построению отличаются от исходника, поэтому их SSIM/PSNR ниже «чистого» кодека — это фактическое поведение пресета, а не ошибка замера.
- HEVC (`libx265`) — host-эталон; приложение его не кодирует (HEIC/HEVC `Unsupported`).
- VMAF в текущей host-сборке недоступен; при подключении FFmpeg с `libvmaf` скрипт автоматически начнёт считать VMAF и применять порог (или нужно `vmaf_required=true` в TOML).
