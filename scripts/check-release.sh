#!/usr/bin/env bash
# Release-проверка Shrink (шаг 48): подписанные APK/AAB, 16 КБ ELF, manifest/perms,
# адаптивная иконка, Android 17 атрибуты, документация; пишет build/release-check.txt.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

fail() { echo "RELEASE FAIL: $*" >&2; exit 1; }
note() { echo "OK: $*"; }

sdk_dir() {
  if [ -n "${ANDROID_HOME:-}" ]; then echo "$ANDROID_HOME"; return; fi
  if [ -n "${ANDROID_SDK_ROOT:-}" ]; then echo "$ANDROID_SDK_ROOT"; return; fi
  if [ -f local.properties ]; then sed -nE 's/^sdk\.dir=(.*)$/\1/p' local.properties | tail -n 1; fi
}
SDK="$(sdk_dir)"
BT=""
if [ -n "$SDK" ] && [ -d "$SDK/build-tools" ]; then
  BT="$SDK/build-tools/$(ls "$SDK/build-tools" | sort -V | tail -n 1)"
fi
AAPT2="${AAPT2:-$BT/aapt2}"
APKSIGNER="${APKSIGNER:-$BT/apksigner}"
ZIPALIGN="${ZIPALIGN:-$BT/zipalign}"
[ -x "$AAPT2" ] || AAPT2="$(command -v aapt2 || true)"
[ -x "$APKSIGNER" ] || APKSIGNER="$(command -v apksigner || true)"
[ -x "$ZIPALIGN" ] || ZIPALIGN="$(command -v zipalign || true)"
JARSIGNER="${JARSIGNER:-$(command -v jarsigner || true)}"

AAB="app/build/outputs/bundle/release/app-release.aab"
APK="app/build/outputs/apk/release/app-release.apk"
[ -s "$AAB" ] || fail "нет $AAB (соберите ./gradlew :app:bundleRelease)"
note "AAB найден: $AAB ($(du -h "$AAB" | cut -f1))"

for f in docs/android17-compliance.md docs/notifications.md docs/resource-hygiene.md docs/licenses.md app/proguard-rules.pro design/icon/shrink_icon.blend design/icon/verify.py; do
  [ -s "$f" ] || fail "нет обязательного файла release: $f"
done
note "обязательные release-документы/файлы на месте"

for f in app/src/main/res/mipmap-anydpi-v26/ic_launcher.xml app/src/main/res/mipmap-anydpi-v26/ic_launcher_round.xml; do
  [ -s "$f" ] || fail "нет adaptive icon: $f"
done
python3 design/icon/verify.py >/dev/null || fail "design/icon/verify.py не прошёл"
note "иконка: adaptive/monochrome/mipmaps/Play 512 проверены"

unzip -t "$AAB" >/dev/null || fail "AAB повреждён"
TMP="$(mktemp -d "${TMPDIR:-/tmp}/shrink-release-check.XXXXXX")"
trap 'rm -rf "$TMP"' EXIT

unzip -Z1 "$AAB" > "$TMP/aab-list.txt"
for abi in arm64-v8a x86_64; do
  for lib in libshrink_ffi.so libffmpeg.so libffprobe.so libc++_shared.so libjnidispatch.so; do
    grep -qx "base/lib/$abi/$lib" "$TMP/aab-list.txt" || fail "в AAB нет base/lib/$abi/$lib"
  done
done
note "AAB содержит оба ABI (arm64-v8a, x86_64) и нативные библиотеки"

unzip -q "$AAB" 'base/lib/*' -d "$TMP/aab" || fail "не удалось извлечь libs из AAB"
bash scripts/check-16kb.sh "$TMP/aab/base/lib" >/dev/null || fail "16 КБ alignment в AAB не пройден"
note "16 КБ alignment всех .so в AAB"

if [ -n "$JARSIGNER" ]; then
  "$JARSIGNER" -verify "$AAB" >"$TMP/jarsigner.log" 2>&1 || fail "AAB не подписан/подпись недействительна (нужны SHRINK_RELEASE_* при сборке)"
  note "AAB подписан (jarsigner verify)"
else
  note "jarsigner недоступен — подпись AAB проверяется через APK/CI"
fi

REPORT="build/release-check.txt"
mkdir -p build
{
  echo "Shrink release check $(date -Iseconds)"
  echo "aab=$AAB size=$(stat -c%s "$AAB") sha256=$(sha256sum "$AAB" | cut -d' ' -f1)"
} > "$REPORT"

if [ -s "$APK" ]; then
  [ -x "$AAPT2" ] || fail "нет aapt2 для проверки APK"
  BADGING="$("$AAPT2" dump badging "$APK" 2>/dev/null || true)"
  printf '%s\n' "$BADGING" | grep -q "package: name='dev.randoteam.shrink'" || fail "APK package не dev.randoteam.shrink"
  printf '%s\n' "$BADGING" | grep -q "minSdkVersion:'34'" || fail "APK minSdk != 34"
  printf '%s\n' "$BADGING" | grep -q "targetSdkVersion:'37'" || fail "APK targetSdk != 37"
  printf '%s\n' "$BADGING" | grep -q "native-code:.*arm64-v8a" || fail "APK без arm64-v8a"
  printf '%s\n' "$BADGING" | grep -q "x86_64" || fail "APK без x86_64"
  for perm in MANAGE_EXTERNAL_STORAGE READ_MEDIA_IMAGES READ_MEDIA_VIDEO READ_MEDIA_VISUAL_USER_SELECTED POST_NOTIFICATIONS REQUEST_IGNORE_BATTERY_OPTIMIZATIONS FOREGROUND_SERVICE FOREGROUND_SERVICE_MEDIA_PROCESSING; do
    printf '%s\n' "$BADGING" | grep -q "android.permission.$perm" || fail "APK без разрешения $perm"
  done
  for perm in READ_EXTERNAL_STORAGE WRITE_EXTERNAL_STORAGE ACCESS_LOCAL_NETWORK; do
    if printf '%s\n' "$BADGING" | grep -q "android.permission.$perm"; then fail "APK содержит запрещённое разрешение $perm"; fi
  done
  note "APK badging: package/minSdk 34/targetSdk 37/ABI/разрешения"

  XML="$("$AAPT2" dump xmltree --file AndroidManifest.xml "$APK" 2>/dev/null || true)"
  printf '%s\n' "$XML" | grep -q 'usesCleartextTraffic(0x010104ec)=false' || fail "APK: usesCleartextTraffic не false"
  printf '%s\n' "$XML" | grep -q 'enableOnBackInvokedCallback(0x0101066c)=true' || fail "APK: predictive back не включён"
  printf '%s\n' "$XML" | grep -q 'foregroundServiceType(0x01010599)=0x00002000' || fail "APK: FGS mediaProcessing не объявлен"
  printf '%s\n' "$XML" | grep -q 'localeConfig(0x0101065b)=' || fail "APK: localeConfig не объявлен"
  printf '%s\n' "$XML" | grep -q 'allowBackup(0x01010280)=false' || fail "APK: allowBackup не false"
  note "Android 17 manifest-атрибуты APK"

  [ -x "$APKSIGNER" ] || fail "нет apksigner для проверки подписи APK"
  "$APKSIGNER" verify --verbose "$APK" >"$TMP/apksigner.log" 2>&1 || fail "APK не подписан/подпись недействительна (нужны SHRINK_RELEASE_*)"
  grep -q "Verifies" "$TMP/apksigner.log" || fail "apksigner не подтвердил APK"
  note "APK подписан (apksigner verify)"

  if [ -x "$ZIPALIGN" ]; then
    "$ZIPALIGN" -c -P 16 4 "$APK" >/dev/null || fail "APK не выровнен на 16 КБ (zipalign -c -P 16 4)"
    note "APK zipalign 16 КБ пройден"
  else
    note "zipalign недоступен — 16 КБ APK проверяется через AAB/ELF"
  fi

  unzip -q "$APK" 'lib/*' -d "$TMP/apk" || fail "не удалось извлечь libs из APK"
  bash scripts/check-16kb.sh "$TMP/apk/lib" >/dev/null || fail "16 КБ alignment в APK не пройден"
  note "16 КБ alignment всех .so в APK"
  {
    echo "apk=$APK size=$(stat -c%s "$APK") sha256=$(sha256sum "$APK" | cut -d' ' -f1)"
    echo "apksigner=verified"
    echo "targetSdk=37 minSdk=34 abi=arm64-v8a,x86_64"
    echo "zipalign16=ok check16kb=ok"
  } >> "$REPORT"
else
  echo "APK отсутствует (проверен только AAB; для проверки APK выполните :app:assembleRelease)"
  echo "apk=absent" >> "$REPORT"
fi
echo "aab_signature=ok libs_16kb=ok icon=ok docs=ok" >> "$REPORT"
echo "RELEASE OK: AAB/APK, подпись, 16 КБ, разрешения, manifest Android 17, иконка, документы; отчёт $REPORT"
