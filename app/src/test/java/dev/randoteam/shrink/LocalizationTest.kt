package dev.randoteam.shrink

import android.content.Context
import android.content.res.Configuration
import androidx.test.core.app.ApplicationProvider
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.util.Locale

/** Проверка EN/RU-локализации (G5.1): полный EN default, RU-ресурсы и переключение через AppText. */
@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "en")
class LocalizationTest {
    private val cyrillic = Regex("[А-Яа-яЁё]")

    private fun localizedContext(base: Context, tag: String): Context {
        val locale = Locale.forLanguageTag(tag)
        val config = Configuration(base.resources.configuration).apply {
            setLocale(locale)
            setLayoutDirection(locale)
        }
        return base.createConfigurationContext(config)
    }

    @Test
    fun englishDefaultHasNoCyrillicAndEveryKeyHasRussianTranslation() {
        val base: Context = ApplicationProvider.getApplicationContext()
        val en = localizedContext(base, "en")
        val ru = localizedContext(base, "ru")
        var differing = 0
        var total = 0
        for (field in R.string::class.java.fields) {
            val id = field.getInt(null)
            val name = field.name
            val enValue = en.getString(id)
            val ruValue = ru.getString(id)
            total++
            assertTrue("EN $name is empty", enValue.isNotBlank())
            assertFalse("Cyrillic leaked into EN default $name: $enValue", cyrillic.containsMatchIn(enValue))
            assertTrue("RU $name is empty", ruValue.isNotBlank())
            if (ruValue != enValue) differing++
        }
        assertTrue("expected all string resources, got $total", total >= 600)
        assertTrue("expected translated RU strings, got $differing", differing >= 400)
        assertEquals("Home", en.getString(R.string.route_home))
        assertEquals("Главная", ru.getString(R.string.route_home))
        assertEquals("Mirror folders", en.getString(R.string.layout_mirror))
        assertEquals("Зеркалировать папки", ru.getString(R.string.layout_mirror))
    }

    @Test
    fun appTextFollowsCurrentResourcesInEnglish() {
        val context: Context = ApplicationProvider.getApplicationContext()
        AppText.init(context)
        assertEquals("Home", AppText.str(R.string.route_home))
        assertEquals("Cancel", AppText.str(R.string.notif_action_cancel))
        assertFalse(cyrillic.containsMatchIn(AppText.str(R.string.notif_action_cancel)))
    }

    @Test
    @Config(qualifiers = "ru")
    fun appTextFollowsCurrentResourcesInRussian() {
        val context: Context = ApplicationProvider.getApplicationContext()
        AppText.init(context)
        assertEquals("Главная", AppText.str(R.string.route_home))
        assertEquals("Отмена", AppText.str(R.string.notif_action_cancel))
        assertTrue(cyrillic.containsMatchIn(AppText.str(R.string.notif_action_cancel)))
        assertEquals("Все", AppText.str(R.string.history_all))
    }
}
