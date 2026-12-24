# ADR 0005 — Дополнения медиа и их сохранение

Статус: принято (2026-12-23)

## Решение

Каждое дополнение описывается `FeatureId` с политикой `Preserve` (по умолчанию) или `Remove` и записью матрицы совместимости `FeatureCompat` для конкретного выхода (кодек/контейнер).

### Фото

| FeatureId | Обнаружение | Сохранение |
|---|---|---|
| `motion_photo` | XMP `GCamera:MicroVideo`, `MicroVideoOffset`, Samsung motion-теги, встроенный MP4/MPF | только target, поддерживающий motion-контейнер (JPEG/Motion Photo, совместимый HEIF); иначе `Incompatible` |
| `ultra_hdr_gainmap` | XMP `hdrgm`, ISO 21496-1 gain map, libultrahdr | JPEG (libultrahdr), AVIF (gain map item), JXL HDR (16-bit/float); иначе `Incompatible` |
| `hdr_gainmap_proxdr` | HDR gain map/ProXDR-метаданные | AVIF/JPEG/JXL по матрице; иначе `Incompatible` |
| `icc_profile`, `exif_xmp`, `gps_location` | сигнатуры JPEG APP1/APP2, EXIF/GPS, XMP, ICC | копирование во все форматы с поддержкой метаданных; `Remove` — явное удаление |
| `animated_image` | несколько кадров GIF/APNG/WebP/HEIC/AVIF/JXL | сохранение кадров в поддерживающие анимированные форматы; иначе `Incompatible` |
| `alpha_channel` | альфа-канал/прозрачность | сохраняется в AVIF/JXL/WebP/PNG/HEIC/TIFF; JPEG — фон/несовместимость по явному выбору |

### Видео

| FeatureId | Обнаружение | Сохранение |
|---|---|---|
| `hdr10`, `hlg`, `color_tags_mastering` | color primaries/transfer/matrix, mastering display, CLL | 10-бит AV1 + метаданные контейнера; проверка probe |
| `hdr10_plus` | dynamic metadata HEVC/AV1 | только при подтверждённой поддержке связки энкодер+муксер; иначе `Incompatible` |
| `dolby_vision` | RPU/DOVI config | только при подтверждённой поддержке (например, `libsvtav1 -dolbyvision` и mp4 muxer, проверяется тестом); иначе `Incompatible` |
| `spherical_360` | spherical/360-метаданные | копирование в MP4/MKV |
| `multi_audio_tracks`, `spatial_audio`, `subtitles`, `chapters`, `cover_art` | потоки/метаданные контейнера | копирование/муксирование в поддерживающий контейнер |

### Поведение UI и ядра

- `feature_summary(selection, output)` считает `N из M` файлов с каждым дополнением; переключатель при `N=0` — `disabled`.
- При `Incompatible` + `Preserve` `EffectivePlan.blocked = true` с причиной и списком затронутых файлов; пользователь выбирает совместимый формат/контейнер, `Remove` или исключает файлы.
- Post-probe после конвертации обязан подтвердить каждое `Preserve`-дополнение; иначе элемент не считается успешным и исходник не может быть удалён.

## Ограничения реализации

Детекторы и сохранение реализуются постепенно (шаги 7, 13, 16, 24, 31, 33, 34). Если формат/энкодер технически не поддерживает перенос (например, Motion Photo в AVIF), это явный `Incompatible`, а не тихая потеря. HDR10+/Dolby Vision включаются только после подтверждения реальным probe на фикстурах.
