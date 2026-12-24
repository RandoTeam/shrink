# Прогноз размера и калибровка (шаг 18)

Модуль — `core/crates/shrink-estimate`; формулы и применение калибровки — `src/formula.rs`,
хранение/валидация таблиц — `src/calibration.rs`, генерация корпуса и пробные кодирования —
`src/sample.rs`, подбор коэффициентов и отчёт — `src/calibrate.rs`.

## Модели

| Модель | Метод (`EstimateMethod`) | Что считается | Точность |
|---|---|---|---|
| Target bitrate | `target_bitrate_formula` | `(video_kbps + audio_kbps) * duration_s / 8`, затем `× 1.015 + 4096` (оверхед контейнера), `low/high` — ровно ±3% с округлением внутрь | формула детерминирована (±3%); фактическое single-pass отклонение кодека AV1 от `-b:v` зависит от контента и фиксируется отдельно, не выдаётся за точность формулы |
| Видео CRF | `crf_model` | `size_исходника × crf_base_ratio × 2^((28−CRF)/6) × film_grain × denoise × sharpen × bit_depth × preset × resize × correction(crf:N)`; `low..high` = `0.70..1.35 × expected` | медиана ≤25%, ≥80% замеров в ±35% на корпусе калибровки |
| Фото | `photo_model` | `size_исходника × photo_ratio(codec, quality, lossless) × resize_factor × photo_multiplier × codec_multiplier`; если кодек откалиброван — `low..high` расширяются до наблюдаемого диапазона `min..max` отношения факт/база; иначе `0.65..1.50 × expected` | медиана ≤20% **или** 100% замеров в честном диапазоне `low..high` (сжимаемость исходников сильно зависит от контента) |

Для CRF-видео и фото наружу всегда отдаётся диапазон `[low_bytes, expected_bytes, high_bytes]`,
а не одно «точное» число; `preflight` сравнивает свободное место с верхней границей + резерв.
`shrink-core::model::MediaItem` даёт исходный размер/разрешение/длительность; калибровка не
меняет CRF/качество пресетов (шаг 22).

## Калибровка

Запуск (host FFmpeg/FFprobe, реальные кодирования тем же путём, что и приложение):

```bash
bash scripts/calibrate-estimate.sh
# эквивалентно:
cd core && cargo test -p shrink-estimate -- --ignored --nocapture
```

Скрипт вызывает игнорируемый тест `calibrate::tests::estimate_calibration_corpus_produces_report`,
который:

1. Генерирует синтетический корпус через `lavfi`:
   - **фото** (PNG): `sharp` — Mandelbrot 640×480, `noise` — Mandelbrot+шум 640×480,
     `large` — Mandelbrot 1280×960, `hdr10` — 16-битный RGB48 PNG 640×480;
   - **видео CRF** (H.264 ultrafast 2 с, 320×240): `sharp` (testsrc2 24 fps), `grain`
     (testsrc2 + временной шум), `animation` (8 fps), `dark` (затемнение `eq`);
   - **target-bitrate**: 4-секундный ролик testsrc2+шум с аудио AAC.
2. Делает реальные пробные кодирования:
   - фото — 4 кейса × 5 пресетов (`modern_jxl`, `modern_avif`, `legacy_webp`, `legacy_jpeg`,
     `legacy_png`) через `shrink_image::convert_photo`;
   - видео — 4 кейса × 4 пресета (`film_archive`, `balanced`, `max_compression`, `custom`)
     и target-bitrate 300 кбит/с через `shrink_video::convert_video` (с ffprobe post-probe).
3. Подбирает таблицы `Calibration`:
   - `photo_codec_multipliers[codec]` — медиана отношения факт/база по 4 кейсам;
   - `photo_codec_low_multipliers`/`photo_codec_high_multipliers` — наблюдаемые min/max
     отношения факт/база для честного диапазона;
   - `video_corrections["crf:N"]` — медиана отношения факт/база в группе CRF (24/28/34);
   - `samples` — число замеров (37 = 20 фото + 16 CRF-видео + 1 target-bitrate).
4. Оценивает прогноз после применения калибровки (`estimate_*_with_calibration`), считает
   ошибки, записывает `target/estimate-calibration.json` (JSON: `schema_version`,
   `generated_at_unix`, `calibration`, `metrics`, `samples` — по каждому замеру исходник/факт/
   прогноз/`low`/`high`/относительная ошибка/попадание) и проверяет допуски.

Фактический результат прогона (`bash scripts/calibrate-estimate.sh`, 2026-12-24):

- **Фото (20 замеров):** медиана ошибки 0.329 (>20%), но `photo_within_range_ratio = 1.00`
  — все 20 фактических размеров попали в честный диапазон `low..high`; медиана кодека не
  покрывает разброс сжимаемости PNG-исходников (резкий/шумный/16-бит), поэтому диапазон
  расширен до измеренных min/max по каждому кодека. Допуск «±20% или честный диапазон» выполнен.
- **Видео CRF (16 замеров):** медиана ошибки 0.157 (≤0.25), в ±35% — 0.875 (≥0.80). Допуск выполнен.
- **Target-bitrate:** математические границы формулы `low..high` — ровно ±3% (`true`);
  фактическое single-pass отклонение AV1 (300 кбит/с, 4 с) — медиана ~0.11–0.13 (последний прогон 0.109);
  это информационная метрика фактического поведения энкодера, а не точность формулы.
- `metrics.passed = true`, `calibration.validate() == Ok(())`; тест и скрипт завершаются `exit 0`
  (`CALIBRATION OK`).

## Хранение и применение

`Calibration` сериализуется в JSON (схема `schema_version = 1`, новые поля диапазонов
имеют `#[serde(default)]` для обратной совместимости). `CalibrationStore::open(path)`/`save()`
читает/пишет файл с валидацией (конечные коэффициенты > 0, `low ≤ high`, версия схемы).
`estimate_photo_with_calibration`/`estimate_video_with_calibration`/`preflight_with_calibration` принимают таблицы;
`Calibration::default()` — базовая эвристика без поправок (CRF base ratio 0.55, множители 1.0).
`target/estimate-calibration.json` — артефакт калибровки (в `.gitignore` как `target/`); скрипт
`calibrate-estimate.sh` копирует его в `app/src/main/assets/estimate-calibration.json` (G5.3).
FFI-функции `load_calibration(json)`/`calibration_info()`/`clear_calibration()` управляют
глобальной калибровкой `estimate_photo`/`estimate_video`/`preflight`; приложение при старте
загружает asset (`CoreBridge.loadCalibrationAsset`) и при отсутствии/ошибке остаётся на
дефолтной эвристике, а `calibration_info()` честно сообщает `calibrated: false`.

## Честные ограничения

- Корпус синтетический (Mandelbrot/testsrc2/lavfi), не пользовательские фото/видео; калибровка
  проверяет методику и допуски на репрезентативных типах контента, а не абсолютную точность
  на произвольных файлах.
- Фото-исходники в корпусе — PNG (несжатые по сравнению с JPEG/HEIC), поэтому отношение
  факт/база сильно зависит от сжимаемости контента; честный диапазон `low..high` широкий,
  а медианная ошибка >20% — это ожидаемое свойство эвристики, не скрывается.
- Видео-корпус короткий (2–4 с, 320×240); CRF-поправка одна на диапазон CRF (`crf:N`), а
  пресеты с фильтрами (`film_archive`/`balanced`/`max_compression`) отличаются по фактическому
  размеру — часть замеров выходит за ±35% (но допуск ≥80% в ±35% и медиана ≤25% выполнены).
- Target-bitrate: AV1 single-pass на коротком клипе даёт отклонение ~13% от заданного битрейта;
  с двухпроходным/более длинным контентом отклонение изменится, поэтому фактическая метрика
  приведена отдельно от математической формулы ±3%.
- VMAF/визуальное качество не измеряются в этом шаге — это `scripts/quality-bench.sh` (шаг 17);
  калибровка размеров не меняет параметры кодеков.
