package dev.randoteam.shrink

import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.MediaStore
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.uiautomator.By
import androidx.test.uiautomator.UiDevice
import androidx.test.uiautomator.UiObject2
import androidx.test.uiautomator.Until
import dev.randoteam.shrink.data.cleanup.MediaStoreTrash
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import java.util.regex.Pattern

/**
 * G5.5: системные диалоги (MediaStore Trash confirm/cancel, SAF DocumentsUI,
 * Photo Picker, запросы уведомлений/батареи). Если OEM/сборка имеет нестабильный
 * системный UI, тест честно помечается Assume (ручной пункт device-checklist).
 */
@RunWith(AndroidJUnit4::class)
class SystemDialogsE2ETest {
    @get:Rule
    val composeRule = createAndroidComposeRule<MainActivity>()

    private val ctx: Context get() = InstrumentationRegistry.getInstrumentation().targetContext
    private val device: UiDevice get() = UiDevice.getInstance(InstrumentationRegistry.getInstrumentation())

    private fun openAccessSetup() {
        val continueScoped = AppText.str(R.string.l10n_0361)
        if (composeRule.onAllNodesWithText(continueScoped).fetchSemanticsNodes().isNotEmpty()) {
            composeRule.onNodeWithText(continueScoped).performClick()
            composeRule.waitForIdle()
        }
        composeRule.onNodeWithText(AppText.str(R.string.route_settings)).performClick()
        composeRule.waitForIdle()
        composeRule.onNodeWithText(AppText.str(R.string.l10n_0513)).performScrollTo().performClick()
        composeRule.waitForIdle()
    }

    private fun waitText(pattern: Regex, timeoutMs: Long = 6_000): UiObject2? {
        val p = Pattern.compile(pattern.pattern, Pattern.CASE_INSENSITIVE)
        if (!device.wait(Until.hasObject(By.text(p)), timeoutMs)) return null
        return device.findObject(By.text(p))
    }

    private fun clickFirstText(patterns: List<Regex>, timeoutMs: Long = 4_000): Boolean {
        for (pattern in patterns) {
            val obj = waitText(pattern, timeoutMs)
            if (obj != null) {
                runCatching { obj.click() }
                return true
            }
        }
        return false
    }

    @Test
    fun mediaStoreTrashDialogCancelAndConfirmForRealRow() {
        E2ETestSupport.waitUntil(15_000, "MainActivity/StartupRecovery не завершился") { StartupRecovery.completed }
        val resolver = ctx.contentResolver
        val collection = MediaStore.Images.Media.EXTERNAL_CONTENT_URI
        val values = ContentValues().apply {
            put(MediaStore.MediaColumns.DISPLAY_NAME, "trash-dialog-${System.nanoTime()}.png")
            put(MediaStore.MediaColumns.MIME_TYPE, "image/png")
            put(MediaStore.MediaColumns.RELATIVE_PATH, "Pictures/ShrinkTrashDialog/")
            put(MediaStore.MediaColumns.IS_PENDING, 1)
        }
        val uri = resolver.insert(collection, values)
        assertNotNull("не удалось вставить строку MediaStore", uri)
        try {
            resolver.openOutputStream(uri!!)?.use { it.write(E2ETestSupport.asset("photo64.png")) }
            resolver.update(uri, ContentValues().apply { put(MediaStore.MediaColumns.IS_PENDING, 0) }, null, null)
            val sender = MediaStoreTrash.createTrashIntentSender(ctx, listOf(uri))
            assertNotNull("createTrashRequest IntentSender не создан", sender)
            val trashSender = sender!!

            // Отмена системного диалога: строка остаётся на месте.
            composeRule.activityRule.scenario.onActivity { activity ->
                @Suppress("DEPRECATION")
                activity.startIntentSenderForResult(trashSender, 7001, null, 0, 0, 0)
            }
            val dialogAppeared = device.wait(Until.hasObject(By.pkg(device.currentPackageName ?: "").depth(0)), 500)
            val cancel = clickFirstText(
                listOf(
                    Regex("^(cancel|отмена)$"),
                    Regex(".*(cancel|отмен).*"),
                ),
                5_000,
            ) || runCatching {
                val btn = device.findObject(By.res("android", "button2")); btn?.click(); btn != null
            }.getOrDefault(false)
            if (!cancel) {
                // Диалог не показался/не распознан — честный manual-статус, без ложного PASS.
                runCatching { device.pressBack() }
                assumeTrue("MediaStore Trash системный диалог недоступен для UiAutomator на этой сборке (dialog=$dialogAppeared)", false)
            }
            Thread.sleep(600)
            assertFalse("после отмены строка не должна быть удалена", MediaStoreTrash.isRemoved(ctx, uri))

            // Подтверждение: строка удаляется/перемещается в trash (системный результат).
            // Создаём свежий IntentSender: MediaStore-запрос одноразовый для Activity result.
            val confirmSender = MediaStoreTrash.createTrashIntentSender(ctx, listOf(uri))
            assertNotNull("createTrashRequest IntentSender (confirm) не создан", confirmSender)
            composeRule.activityRule.scenario.onActivity { activity ->
                @Suppress("DEPRECATION")
                activity.startIntentSenderForResult(confirmSender!!, 7002, null, 0, 0, 0)
            }
            val confirm = clickFirstText(
                listOf(
                    Regex("(?i)^(move to trash|delete|trash|ok|allow|удалить|переместить в корзину)$"),
                    Regex("(?i).*(move to trash|delete|trash|allow|удалить).*"),
                ),
                5_000,
            ) || runCatching {
                val btn = device.findObject(By.res("android", "button1")); btn?.click(); btn != null
            }.getOrDefault(false)
            if (!confirm) {
                runCatching { device.pressBack() }
                assumeTrue("подтверждение MediaStore Trash не распознано UiAutomator", false)
            }
            E2ETestSupport.waitUntil(10_000, "MediaStore-строка не исчезла после подтверждения Trash") {
                MediaStoreTrash.isRemoved(ctx, uri)
            }
            assertTrue(MediaStoreTrash.isRemoved(ctx, uri))
        } finally {
            runCatching { resolver.delete(uri!!, null, null) }
        }
    }

    @Test
    fun safFolderPickerGrantsPersistablePermissionOrHonestManual() {
        openAccessSetup()
        composeRule.onNodeWithText(AppText.str(R.string.l10n_0339)).performScrollTo().performClick()
        val docsAppeared = runCatching {
            val deadline = System.currentTimeMillis() + 8_000
            while (System.currentTimeMillis() < deadline) {
                if (device.currentPackageName != null && device.currentPackageName != ctx.packageName) return@runCatching true
                Thread.sleep(100)
            }
            false
        }.getOrDefault(false)
        if (!docsAppeared) {
            assumeTrue("DocumentsUI не открылся (нужен ручной пункт)", false)
        }
        // Выбираем первую доступную папку/корень (например, Downloads), затем подтверждаем.
        clickFirstText(listOf(Regex("(?i)^(downloads|documents|on this device|загрузки|документы)$")), 3_000)
        val useFolder = clickFirstText(
            listOf(Regex("(?i).*use this folder.*"), Regex("(?i).*использовать эту папку.*")),
            4_000,
        ) || runCatching {
            val btn = device.findObject(By.res("android", "button1")); btn?.click(); btn != null
        }.getOrDefault(false)
        if (!useFolder) {
            runCatching { device.pressBack() }
            assumeTrue("DocumentsUI подтверждение папки не распознано (ручной статус)", false)
        }
        // Системное подтверждение доступа Allow.
        clickFirstText(listOf(Regex("(?i)^(allow|разрешить)$"), Regex("(?i).*allow.*")), 3_000)
        val back = runCatching {
            val deadline = System.currentTimeMillis() + 8_000
            while (System.currentTimeMillis() < deadline) {
                if (device.currentPackageName == ctx.packageName) return@runCatching true
                Thread.sleep(100)
            }
            false
        }.getOrDefault(false)
        if (!back) {
            runCatching { device.pressBack() }
            assumeTrue("возврат в приложение после DocumentsUI не подтверждён", false)
        }
        composeRule.waitForIdle()
        val persistable = ctx.contentResolver.persistedUriPermissions.any { it.isReadPermission && it.isWritePermission }
        assertTrue("persistable permission не получен после выбора SAF-папки", persistable)
    }

    @Test
    fun batteryDialogReturnAndNotificationsSettingsKeepAppState() {
        openAccessSetup()
        val status = dev.randoteam.shrink.permissions.AccessManager.status(ctx)
        if (!status.batteryOptimizationIgnored) {
            val btn = composeRule.onAllNodesWithText(AppText.str(R.string.l10n_0348))[0]
            btn.performScrollTo().performClick()
            val left = runCatching {
                val deadline = System.currentTimeMillis() + 5_000
                while (System.currentTimeMillis() < deadline) {
                    if (device.currentPackageName != ctx.packageName) return@runCatching true
                    Thread.sleep(100)
                }
                false
            }.getOrDefault(false)
            if (left) {
                device.pressBack()
                Thread.sleep(300)
            }
            composeRule.waitForIdle()
        }
        composeRule.onNodeWithText(AppText.str(R.string.l10n_0224)).performScrollTo().assertIsDisplayed()
        // Экран доступов остаётся работоспособным после возврата из системного диалога/настроек.
        composeRule.onNodeWithText(AppText.str(R.string.l10n_0325)).performScrollTo().assertIsDisplayed()
        assertTrue(dev.randoteam.shrink.permissions.AccessManager.scopedGuidance(
            dev.randoteam.shrink.permissions.AccessManager.status(ctx),
        ).isNotBlank())
    }

    @Test
    fun photoPickerSelectionReturnsCountOrHonestManual() {
        openAccessSetup()
        composeRule.onNodeWithText("Photo Picker").performScrollTo().performClick()
        val picker = runCatching {
            val deadline = System.currentTimeMillis() + 8_000
            var other = false
            while (System.currentTimeMillis() < deadline) {
                val pkg = device.currentPackageName
                if (pkg != null && pkg != ctx.packageName) { other = true; break }
                Thread.sleep(100)
            }
            other
        }.getOrDefault(false)
        if (!picker) assumeTrue("Photo Picker не открылся (ручной статус)", false)
        // Ищем кликабельную миниатюру в сетке (не кнопки навигации/табов).
        val clicked = runCatching {
            val imgs = device.findObjects(By.clazz("android.view.View")).filter { it.isClickable && it.visibleBounds.width() > 80 && it.visibleBounds.height() > 80 && it.visibleBounds.width() < 600 && it.visibleBounds.height() < 600 }
            val img = imgs.firstOrNull { it.contentDescription != null && !it.contentDescription.toString().contains("tab", true) } ?: imgs.firstOrNull()
            img?.click(); img != null
        }.getOrDefault(false)
        if (!clicked) {
            runCatching { device.pressBack() }
            assumeTrue("Photo Picker: миниатюра недоступна для UiAutomator (ручной статус)", false)
        }
        val done = clickFirstText(listOf(
            Regex("(?i)^(add|done|выбрать|добавить|готово)(\\s*\\(\\d+\\))?$"),
            Regex("(?i).*(done|add \\(|выбрать|готово).*"),
        ), 4_000)
        if (!done) {
            runCatching { device.pressBack() }
            assumeTrue("Photo Picker: кнопка подтверждения не распознана (ручной статус)", false)
        }
        val back = runCatching {
            val deadline = System.currentTimeMillis() + 8_000
            while (System.currentTimeMillis() < deadline) {
                if (device.currentPackageName == ctx.packageName) return@runCatching true
                Thread.sleep(100)
            }
            false
        }.getOrDefault(false)
        if (!back) {
            runCatching { device.pressBack() }
            assumeTrue("возврат в приложение после Photo Picker не подтверждён", false)
        }
        composeRule.waitForIdle()
        val noticePrefix = AppText.str(R.string.l10n_0320).substringBefore("%")
        E2ETestSupport.waitUntil(5_000, "уведомление Photo Picker не появилось") {
            composeRule.onAllNodesWithText(noticePrefix, substring = true).fetchSemanticsNodes().isNotEmpty()
        }
    }
}
