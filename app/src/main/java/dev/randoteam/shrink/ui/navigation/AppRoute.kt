package dev.randoteam.shrink.ui.navigation

import androidx.annotation.StringRes
import dev.randoteam.shrink.R
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue

/** Маршруты приложения (шаг 27): вкладки + вложенные экраны с back-stack. */
enum class AppRoute(@StringRes val titleRes: Int, val isRootTab: Boolean = false) {
    ONBOARDING(R.string.route_onboarding),
    HOME(R.string.route_home, isRootTab = true),
    LIBRARY(R.string.route_library, isRootTab = true),
    PLAN(R.string.route_plan, isRootTab = true),
    PROGRESS(R.string.route_progress, isRootTab = true),
    RESULT(R.string.route_result),
    HISTORY(R.string.route_history),
    SETTINGS(R.string.route_settings, isRootTab = true),
    ACCESS_SETUP(R.string.route_access_setup),
    LICENSES(R.string.route_licenses),
    COMPARE(R.string.route_compare),
    ;

    val title: String get() = dev.randoteam.shrink.AppText.str(titleRes)
}

val ROOT_TABS = listOf(AppRoute.HOME, AppRoute.LIBRARY, AppRoute.PLAN, AppRoute.PROGRESS, AppRoute.SETTINGS)

/** Навигатор с явным back-stack; переживает поворот за счёт rememberSaveable текущего маршрута. */
class AppNavigator(initial: AppRoute = AppRoute.HOME) {
    var current by mutableStateOf(initial)
        private set
    private val stack = mutableStateListOf<AppRoute>()

    init {
        stack.add(initial)
    }

    fun navigate(route: AppRoute) {
        if (route.isRootTab) {
            switchTab(route)
            return
        }
        if (stack.lastOrNull() != route) {
            stack.add(route)
            current = route
        }
    }

    fun switchTab(route: AppRoute) {
        stack.clear()
        stack.add(route)
        current = route
    }

    /** Возврат назад; false, если уже на корне. */
    fun back(): Boolean {
        if (stack.size <= 1) return false
        stack.removeAt(stack.lastIndex)
        current = stack.last()
        return true
    }

    fun clearTo(route: AppRoute) = switchTab(route)

    fun stackSnapshot(): List<AppRoute> = stack.toList()
}
