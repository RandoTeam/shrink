package dev.randoteam.shrink

import dev.randoteam.shrink.ui.navigation.AppNavigator
import dev.randoteam.shrink.ui.navigation.AppRoute
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** Unit-тесты back-stack навигации (шаг 27). */
class AppNavigationTest {
    @Test
    fun nestedRoutePushesAndBackRestoresRootTab() {
        val nav = AppNavigator(AppRoute.HOME)
        nav.navigate(AppRoute.ACCESS_SETUP)
        assertEquals(AppRoute.ACCESS_SETUP, nav.current)
        assertEquals(listOf(AppRoute.HOME, AppRoute.ACCESS_SETUP), nav.stackSnapshot())
        assertTrue(nav.back())
        assertEquals(AppRoute.HOME, nav.current)
        assertFalse(nav.back())
    }

    @Test
    fun switchingTabResetsStack() {
        val nav = AppNavigator(AppRoute.HOME)
        nav.navigate(AppRoute.ACCESS_SETUP)
        nav.navigate(AppRoute.LICENSES)
        nav.switchTab(AppRoute.LIBRARY)
        assertEquals(AppRoute.LIBRARY, nav.current)
        assertEquals(listOf(AppRoute.LIBRARY), nav.stackSnapshot())
        assertFalse(nav.back())
    }

    @Test
    fun navigateRootTabActsAsSwitchTabAndDuplicateNestedRouteIsIgnored() {
        val nav = AppNavigator(AppRoute.RESULT)
        nav.navigate(AppRoute.HOME)
        assertEquals(listOf(AppRoute.HOME), nav.stackSnapshot())
        nav.navigate(AppRoute.HISTORY)
        nav.navigate(AppRoute.HISTORY)
        assertEquals(listOf(AppRoute.HOME, AppRoute.HISTORY), nav.stackSnapshot())
    }
}
