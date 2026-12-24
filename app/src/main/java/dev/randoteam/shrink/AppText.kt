package dev.randoteam.shrink

import android.content.Context
import androidx.annotation.StringRes

/**
 * Единый доступ к строковым ресурсам из Compose, сервиса, уведомлений и моделей (G5.1).
 * Контекст инициализируется в `ShrinkApplication.onCreate` и обновляется в `MainActivity`,
 * поэтому `getString` всегда использует актуальную конфигурацию локали (en default / ru).
 */
object AppText {
    @Volatile
    private var appContext: Context? = null

    fun init(context: Context) {
        appContext = context.applicationContext
    }

    fun str(@StringRes id: Int, vararg args: Any?): String {
        val context = appContext ?: error("AppText is not initialized (ShrinkApplication.onCreate)")
        if (args.isEmpty()) return context.getString(id)
        val safe = Array<Any>(args.size) { args[it] ?: "null" }
        return context.getString(id, *safe)
    }
}

class ShrinkApplication : android.app.Application() {
    override fun onCreate() {
        super.onCreate()
        AppText.init(this)
    }
}
