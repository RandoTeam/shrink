# Отчёт quality-bench

Сгенерировано: 2026-12-24 11:37 UTC  
Host FFmpeg: `ffmpeg version 8.1.2-2ubuntu2 Copyright (c) 2000-2026 the FFmpeg developers`  
VMAF (libvmaf): SKIPPED — фильтр libvmaf отсутствует в host FFmpeg (порог не применялся)

**Итог:** PASS — фото-замеров: 28, видео-замеров: 25, FAIL: 0, ошибок: 0.

## Пороги (`scripts/quality-bench.toml`)

| Порог | Значение |
|---|---:|
| photo_min_ssim | 0.78 |
| photo_min_psnr_db | 24.0 |
| lossless_min_ssim | 0.999 |
| lossless_min_psnr_db | 45.0 |
| video_min_ssim | 0.75 |
| video_min_psnr_db | 27.0 |
| vmaf_min | 70.0 (required=False) |

## Фото-кандидаты и пресеты

| id | Название | Кодек | Параметры |
|---|---|---|---|
| `jxl_modern` | JPEG XL — современный баланс | jxl | quality=90, effort=7, lossless=False |
| `jxl_lossless` | JPEG XL lossless | jxl | quality=100, effort=7, lossless=True |
| `avif_modern` | AVIF — максимальная совместимость | avif | quality=82, effort=6, lossless=False |
| `webp_legacy` | WebP | webp | quality=85, effort=4, lossless=False |
| `jpeg_legacy` | JPEG | jpeg | quality=88, effort=4, lossless=False |
| `png_lossless` | PNG lossless | png | quality=100, effort=6, lossless=True |
| `hevc_ref` | HEVC (host-эталон) | hevc | quality=28, effort=0, lossless=False (host-эталон, в приложении HEVC/HEIC-кодирование Unsupported) |

### Видео-пресеты (AV1 SVT-AV1) и host-эталон

| id | Название | Энкодер | Контейнер | preset | CRF | bit_depth | grain | denoise | sharpen | deband |
|---|---|---|---|---:|---:|---:|---:|---:|---:|---|
| `film_archive` | Плёночный архив | libsvtav1 | mp4 | 5 | 24 | 10 | 12 | 1 | 1 | True |
| `balanced` | Баланс | libsvtav1 | mp4 | 6 | 28 | 10 | 8 | 1 | 1 | False |
| `max_compression` | Максимум сжатия | libsvtav1 | mkv | 7 | 34 | 10 | 6 | 2 | 1 | True |
| `custom` | Пользовательский | libsvtav1 | mp4 | 6 | 28 | 10 | 0 | 0 | 0 | False |
| `hevc_ref` | HEVC (host-эталон) | libx265 | mp4 | ultrafast | 28 | 10 | 0 | 0 | 0 | False |

## Фото: SSIM/PSNR/размер против исходного синтетического корпуса

| Кейс | Кандидат | Размер | Доля от исходника | SSIM | PSNR | VMAF | Статус | A/B лист |
|---|---|---:|---:|---:|---:|---:|---|---|
| sharp | `jxl_modern` (JPEG XL — современный баланс) | 43.8 КиБ | 0.210 | 0.9607 | 33.78 дБ | — | OK | [лист](../build/quality-report/sheets/photo_sharp_jxl_modern.png) |
| sharp | `jxl_lossless` (JPEG XL lossless) | 142.2 КиБ | 0.684 | 1.0000 | ∞ | — | OK | [лист](../build/quality-report/sheets/photo_sharp_jxl_lossless.png) |
| sharp | `avif_modern` (AVIF — максимальная совместимость) | 19.2 КиБ | 0.092 | 0.9386 | 25.87 дБ | — | OK | [лист](../build/quality-report/sheets/photo_sharp_avif_modern.png) |
| sharp | `webp_legacy` (WebP) | 25.0 КиБ | 0.120 | 0.9341 | 25.90 дБ | — | OK | [лист](../build/quality-report/sheets/photo_sharp_webp_legacy.png) |
| sharp | `jpeg_legacy` (JPEG) | 26.2 КиБ | 0.126 | 0.9245 | 25.57 дБ | — | OK | [лист](../build/quality-report/sheets/photo_sharp_jpeg_legacy.png) |
| sharp | `png_lossless` (PNG lossless) | 207.9 КиБ | 1.000 | 1.0000 | ∞ | — | OK | [лист](../build/quality-report/sheets/photo_sharp_png_lossless.png) |
| sharp | `hevc_ref` (HEVC (host-эталон)) | 15.1 КиБ | 0.073 | 0.9088 | 25.08 дБ | — | OK | [лист](../build/quality-report/sheets/photo_sharp_hevc_ref.png) |
| noise | `jxl_modern` (JPEG XL — современный баланс) | 62.7 КиБ | 0.106 | 0.8650 | 31.99 дБ | — | OK | [лист](../build/quality-report/sheets/photo_noise_jxl_modern.png) |
| noise | `jxl_lossless` (JPEG XL lossless) | 500.9 КиБ | 0.848 | 1.0000 | ∞ | — | OK | [лист](../build/quality-report/sheets/photo_noise_jxl_lossless.png) |
| noise | `avif_modern` (AVIF — максимальная совместимость) | 19.8 КиБ | 0.034 | 0.8286 | 25.63 дБ | — | OK | [лист](../build/quality-report/sheets/photo_noise_avif_modern.png) |
| noise | `webp_legacy` (WebP) | 30.9 КиБ | 0.052 | 0.8281 | 25.65 дБ | — | OK | [лист](../build/quality-report/sheets/photo_noise_webp_legacy.png) |
| noise | `jpeg_legacy` (JPEG) | 26.6 КиБ | 0.045 | 0.8195 | 25.35 дБ | — | OK | [лист](../build/quality-report/sheets/photo_noise_jpeg_legacy.png) |
| noise | `png_lossless` (PNG lossless) | 590.7 КиБ | 1.000 | 1.0000 | ∞ | — | OK | [лист](../build/quality-report/sheets/photo_noise_png_lossless.png) |
| noise | `hevc_ref` (HEVC (host-эталон)) | 15.1 КиБ | 0.026 | 0.8024 | 24.87 дБ | — | OK | [лист](../build/quality-report/sheets/photo_noise_hevc_ref.png) |
| large | `jxl_modern` (JPEG XL — современный баланс) | 121.4 КиБ | 0.181 | 0.9644 | 34.89 дБ | — | OK | [лист](../build/quality-report/sheets/photo_large_jxl_modern.png) |
| large | `jxl_lossless` (JPEG XL lossless) | 404.9 КиБ | 0.605 | 1.0000 | ∞ | — | OK | [лист](../build/quality-report/sheets/photo_large_jxl_lossless.png) |
| large | `avif_modern` (AVIF — максимальная совместимость) | 53.1 КиБ | 0.079 | 0.9532 | 27.13 дБ | — | OK | [лист](../build/quality-report/sheets/photo_large_avif_modern.png) |
| large | `webp_legacy` (WebP) | 70.7 КиБ | 0.106 | 0.9479 | 27.17 дБ | — | OK | [лист](../build/quality-report/sheets/photo_large_webp_legacy.png) |
| large | `jpeg_legacy` (JPEG) | 77.4 КиБ | 0.116 | 0.9437 | 26.84 дБ | — | OK | [лист](../build/quality-report/sheets/photo_large_jpeg_legacy.png) |
| large | `png_lossless` (PNG lossless) | 668.7 КиБ | 1.000 | 1.0000 | ∞ | — | OK | [лист](../build/quality-report/sheets/photo_large_png_lossless.png) |
| large | `hevc_ref` (HEVC (host-эталон)) | 35.8 КиБ | 0.054 | 0.9291 | 26.40 дБ | — | OK | [лист](../build/quality-report/sheets/photo_large_hevc_ref.png) |
| hdr10 | `jxl_modern` (JPEG XL — современный баланс) | 43.7 КиБ | 0.093 | 0.9611 | 33.82 дБ | — | OK | [лист](../build/quality-report/sheets/photo_hdr10_jxl_modern.png) |
| hdr10 | `jxl_lossless` (JPEG XL lossless) | 436.5 КиБ | 0.930 | 1.0000 | ∞ | — | OK | [лист](../build/quality-report/sheets/photo_hdr10_jxl_lossless.png) |
| hdr10 | `avif_modern` (AVIF — максимальная совместимость) | 19.2 КиБ | 0.041 | 0.9385 | 25.87 дБ | — | OK | [лист](../build/quality-report/sheets/photo_hdr10_avif_modern.png) |
| hdr10 | `webp_legacy` (WebP) | 25.0 КиБ | 0.053 | 0.9341 | 25.90 дБ | — | OK | [лист](../build/quality-report/sheets/photo_hdr10_webp_legacy.png) |
| hdr10 | `jpeg_legacy` (JPEG) | 26.2 КиБ | 0.056 | 0.9248 | 25.57 дБ | — | OK | [лист](../build/quality-report/sheets/photo_hdr10_jpeg_legacy.png) |
| hdr10 | `png_lossless` (PNG lossless) | 469.3 КиБ | 1.000 | 1.0000 | ∞ | — | OK | [лист](../build/quality-report/sheets/photo_hdr10_png_lossless.png) |
| hdr10 | `hevc_ref` (HEVC (host-эталон)) | 15.2 КиБ | 0.032 | 0.9063 | 25.08 дБ | — | OK | [лист](../build/quality-report/sheets/photo_hdr10_hevc_ref.png) |

## Видео: SSIM/PSNR/размер против исходного синтетического корпуса

| Кейс | Пресет | Размер | Доля от исходника | SSIM | PSNR | VMAF | Статус | A/B лист |
|---|---|---:|---:|---:|---:|---:|---|---|
| sharp | `film_archive` (Плёночный архив) | 59.9 КиБ | 0.652 | 0.9725 | 37.08 дБ | — | OK | [лист](../build/quality-report/sheets/video_sharp_film_archive.png) |
| sharp | `balanced` (Баланс) | 58.1 КиБ | 0.632 | 0.9755 | 37.08 дБ | — | OK | [лист](../build/quality-report/sheets/video_sharp_balanced.png) |
| sharp | `max_compression` (Максимум сжатия) | 43.1 КиБ | 0.469 | 0.9465 | 28.92 дБ | — | OK | [лист](../build/quality-report/sheets/video_sharp_max_compression.png) |
| sharp | `custom` (Пользовательский) | 39.9 КиБ | 0.434 | 0.9957 | 45.95 дБ | — | OK | [лист](../build/quality-report/sheets/video_sharp_custom.png) |
| sharp | `hevc_ref` (HEVC (host-эталон)) | 32.8 КиБ | 0.357 | 0.9614 | 35.45 дБ | — | OK | [лист](../build/quality-report/sheets/video_sharp_hevc_ref.png) |
| grain | `film_archive` (Плёночный архив) | 238.7 КиБ | 0.579 | 0.8569 | 33.64 дБ | — | OK | [лист](../build/quality-report/sheets/video_grain_film_archive.png) |
| grain | `balanced` (Баланс) | 164.9 КиБ | 0.400 | 0.8441 | 33.40 дБ | — | OK | [лист](../build/quality-report/sheets/video_grain_balanced.png) |
| grain | `max_compression` (Максимум сжатия) | 48.3 КиБ | 0.117 | 0.7842 | 28.07 дБ | — | OK | [лист](../build/quality-report/sheets/video_grain_max_compression.png) |
| grain | `custom` (Пользовательский) | 76.8 КиБ | 0.186 | 0.8317 | 35.01 дБ | — | OK | [лист](../build/quality-report/sheets/video_grain_custom.png) |
| grain | `hevc_ref` (HEVC (host-эталон)) | 34.5 КиБ | 0.084 | 0.7918 | 32.37 дБ | — | OK | [лист](../build/quality-report/sheets/video_grain_hevc_ref.png) |
| animation | `film_archive` (Плёночный архив) | 25.7 КиБ | 0.601 | 0.9734 | 37.15 дБ | — | OK | [лист](../build/quality-report/sheets/video_animation_film_archive.png) |
| animation | `balanced` (Баланс) | 23.3 КиБ | 0.545 | 0.9757 | 37.05 дБ | — | OK | [лист](../build/quality-report/sheets/video_animation_balanced.png) |
| animation | `max_compression` (Максимум сжатия) | 18.4 КиБ | 0.431 | 0.9736 | 36.60 дБ | — | OK | [лист](../build/quality-report/sheets/video_animation_max_compression.png) |
| animation | `custom` (Пользовательский) | 16.2 КиБ | 0.380 | 0.9959 | 45.90 дБ | — | OK | [лист](../build/quality-report/sheets/video_animation_custom.png) |
| animation | `hevc_ref` (HEVC (host-эталон)) | 25.4 КиБ | 0.594 | 0.9741 | 38.19 дБ | — | OK | [лист](../build/quality-report/sheets/video_animation_hevc_ref.png) |
| dark | `film_archive` (Плёночный архив) | 51.0 КиБ | 0.566 | 0.9365 | 42.16 дБ | — | OK | [лист](../build/quality-report/sheets/video_dark_film_archive.png) |
| dark | `balanced` (Баланс) | 48.7 КиБ | 0.541 | 0.9608 | 41.94 дБ | — | OK | [лист](../build/quality-report/sheets/video_dark_balanced.png) |
| dark | `max_compression` (Максимум сжатия) | 34.4 КиБ | 0.382 | 0.9248 | 30.90 дБ | — | OK | [лист](../build/quality-report/sheets/video_dark_max_compression.png) |
| dark | `custom` (Пользовательский) | 34.8 КиБ | 0.386 | 0.9850 | 45.23 дБ | — | OK | [лист](../build/quality-report/sheets/video_dark_custom.png) |
| dark | `hevc_ref` (HEVC (host-эталон)) | 25.7 КиБ | 0.286 | 0.9225 | 36.55 дБ | — | OK | [лист](../build/quality-report/sheets/video_dark_hevc_ref.png) |
| hdr10 | `film_archive` (Плёночный архив) | 59.9 КиБ | 0.682 | 0.9698 | 36.30 дБ | — | OK | [лист](../build/quality-report/sheets/video_hdr10_film_archive.png) |
| hdr10 | `balanced` (Баланс) | 48.4 КиБ | 0.551 | 0.9723 | 36.30 дБ | — | OK | [лист](../build/quality-report/sheets/video_hdr10_balanced.png) |
| hdr10 | `max_compression` (Максимум сжатия) | 43.3 КиБ | 0.493 | 0.9448 | 28.38 дБ | — | OK | [лист](../build/quality-report/sheets/video_hdr10_max_compression.png) |
| hdr10 | `custom` (Пользовательский) | 39.0 КиБ | 0.444 | 0.9961 | 45.72 дБ | — | OK | [лист](../build/quality-report/sheets/video_hdr10_custom.png) |
| hdr10 | `hevc_ref` (HEVC (host-эталон)) | 33.9 КиБ | 0.386 | 0.9614 | 35.29 дБ | — | OK | [лист](../build/quality-report/sheets/video_hdr10_hevc_ref.png) |

## Корпус

- Фото: `sharp` (Резкость/детали (фрактал)), `noise` (Шум), `large` (Крупное фото), `hdr10` (10-бит HDR (16-bit PNG))
- Видео: `sharp` (Резкость/детали), `grain` (Плёночное зерно), `animation` (Анимация (низкий FPS)), `dark` (Тёмная сцена), `hdr10` (10-бит HDR10)

## Честные ограничения

- VMAF считается только при наличии фильтра `libvmaf` в host FFmpeg; в текущей сборке его нет — в таблицах `—`, SKIPPED, порог `vmaf_required=false`. Это не имитация VMAF.
- HEVC (`libx265`) — только host-эталон для сравнения; в приложении HEVC/HEIC-кодирование `Unsupported` (шаг 11.2), в поставку не входит.
- Корпус синтетический (lavfi), метрики SSIM/PSNR против исходника; фото-метрики нормализованы в RGB24 (JXL декодируется в RGB, остальные в YUV — сравнение в одном пространстве); фильтры пресетов (nlmeans/deband/unsharp/film grain) меняют картинку, поэтому их SSIM/PSNR ниже «чистого» кодека — это фактическое поведение пресета.
- A/B листы содержат первый кадр (слева исходник, справа кандидат): `build/quality-report/sheets/*.png`; JSON с числами: `build/quality-report/metrics.json`.
