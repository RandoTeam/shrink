package dev.randoteam.shrink

import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import dev.randoteam.shrink.data.soc.MemoryProbe
import dev.randoteam.shrink.ui.theme.ShrinkTheme

class MainActivity : ComponentActivity() {
    val resumeTick = mutableIntStateOf(0)
    val openProgressTick = mutableIntStateOf(0)

    override fun onResume() {
        super.onResume()
        resumeTick.intValue++
    }

    override fun onTrimMemory(level: Int) {
        super.onTrimMemory(level)
        MemoryProbe.noteTrim(level)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        if (intent.getBooleanExtra("open_progress", false)) openProgressTick.intValue++
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        AppText.init(this)
        enableEdgeToEdge()
        setContent {
            val ctx = this
            val settingsState = remember { mutableStateOf(SettingsStore.load(ctx)) }
            val settings = settingsState.value
            val dark = settings.darkTheme ?: isSystemInDarkTheme()
            ShrinkTheme(darkTheme = dark, dynamicColor = settings.dynamicColor) {
                ShrinkApp(
                    resumeTick = resumeTick.intValue,
                    openProgressTick = openProgressTick.intValue,
                    initialOpenProgress = intent?.getBooleanExtra("open_progress", false) == true,
                    settings = settings,
                    onSettingsChange = {
                        settingsState.value = it
                        SettingsStore.save(ctx, it)
                    },
                )
            }
        }
    }
}
