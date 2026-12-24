#!/usr/bin/env bash
# Проверяет манифест и ресурсы разрешений по решению v3 плана:
#  - MANAGE_EXTERNAL_STORAGE объявлен с tools:ignore="ScopedStorage" (all-files доступ,
#    дистрибуция только GitHub, Play-политика не применяется);
#  - объявлены READ_MEDIA_IMAGES/VIDEO/VISUAL_USER_SELECTED, POST_NOTIFICATIONS,
#    REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, FOREGROUND_SERVICE, FOREGROUND_SERVICE_MEDIA_PROCESSING;
#  - устаревшие READ_EXTERNAL_STORAGE/WRITE_EXTERNAL_STORAGE НЕ объявлены;
#  - FGS-тип mediaProcessing объявлен у сервиса;
#  - rationale-строки запросов существуют;
#  - документация содержит ручной чек-лист системных диалогов (включая «All files access»).
set -euo pipefail
cd "$(dirname "$0")/.."

manifest=app/src/main/AndroidManifest.xml
strings=app/src/main/res/values/strings.xml
docs=docs/permissions.md

fail=0
fail_msg() { echo "FAIL: $*" >&2; fail=1; }
ok_msg() { echo "OK: $*"; }

[ -s "$manifest" ] || { echo "FAIL: нет $manifest" >&2; exit 1; }
[ -s "$strings" ] || { echo "FAIL: нет $strings" >&2; exit 1; }
[ -s "$docs" ] || { echo "FAIL: нет $docs" >&2; exit 1; }

required=(
  MANAGE_EXTERNAL_STORAGE
  READ_MEDIA_IMAGES
  READ_MEDIA_VIDEO
  READ_MEDIA_VISUAL_USER_SELECTED
  POST_NOTIFICATIONS
  REQUEST_IGNORE_BATTERY_OPTIMIZATIONS
  FOREGROUND_SERVICE
  FOREGROUND_SERVICE_MEDIA_PROCESSING
)
for perm in "${required[@]}"; do
  if grep -q "android.permission.${perm}\"" "$manifest"; then
    ok_msg "разрешение объявлено: $perm"
  else
    fail_msg "нет разрешения в манифесте: $perm"
  fi
done

for perm in READ_EXTERNAL_STORAGE WRITE_EXTERNAL_STORAGE; do
  if grep -q "android.permission.${perm}\"" "$manifest"; then
    fail_msg "устаревшее разрешение объявлено: $perm"
  else
    ok_msg "устаревшего разрешения нет: $perm"
  fi
done

flat_manifest=$(tr '\n' ' ' < "$manifest")
if printf '%s' "$flat_manifest" | grep -Eq '<uses-permission[^>]*android.permission.MANAGE_EXTERNAL_STORAGE"[^>]*tools:ignore="ScopedStorage"[^>]*>'; then
  ok_msg 'MANAGE_EXTERNAL_STORAGE помечен tools:ignore="ScopedStorage"'
else
  fail_msg 'MANAGE_EXTERNAL_STORAGE без tools:ignore="ScopedStorage"'
fi

if printf '%s' "$flat_manifest" | grep -Eq '<service[^>]*foregroundServiceType="[^"]*mediaProcessing'; then
  ok_msg 'FGS-тип mediaProcessing объявлен у сервиса'
else
  fail_msg 'у сервиса не объявлен foregroundServiceType="mediaProcessing"'
fi

for key in access_all_files_rationale access_notifications_rationale access_battery_rationale access_all_files_denied_guidance; do
  if grep -q "name=\"${key}\"" "$strings"; then
    ok_msg "rationale-строка есть: $key"
  else
    fail_msg "нет rationale-строки: $key"
  fi
done
if [ -s app/src/main/res/values-ru/strings.xml ]; then
  for key in access_all_files_rationale access_notifications_rationale access_battery_rationale access_all_files_denied_guidance; do
    if grep -q "name=\"${key}\"" app/src/main/res/values-ru/strings.xml; then
      ok_msg "rationale-строка есть (ru): $key"
    else
      fail_msg "нет rationale-строки в values-ru: $key"
    fi
  done
fi

if grep -q 'All files access' "$docs" && grep -q 'Ручной чек-лист' "$docs"; then
  ok_msg 'docs/permissions.md содержит ручной чек-лист (включая «All files access»)'
else
  fail_msg 'docs/permissions.md не описывает ручной чек-лист системных диалогов / «All files access»'
fi

if [ "$fail" -ne 0 ]; then
  echo "Permissions FAIL" >&2
  exit 1
fi
echo "Permissions OK: манифест, rationale-строки и документация соответствуют политике v3"
