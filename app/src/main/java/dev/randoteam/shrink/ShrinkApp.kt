package dev.randoteam.shrink

import android.content.Context
import android.content.Intent
import android.os.Handler
import android.os.Looper
import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.ContentTransform
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.ExperimentalSharedTransitionApi
import androidx.compose.animation.SharedTransitionLayout
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Tab
import androidx.compose.material3.TabRow
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.randoteam.shrink.data.db.ShrinkDatabase
import dev.randoteam.shrink.data.jobs.JobHistoryRepository
import dev.randoteam.shrink.data.jobs.StagingCleanup
import dev.randoteam.shrink.data.media.FeatureCache
import dev.randoteam.shrink.data.media.FeatureProbeRepository
import dev.randoteam.shrink.ui.compare.CompareRequest
import dev.randoteam.shrink.ui.compare.CompareScreen
import dev.randoteam.shrink.ui.history.HistoryScreen
import dev.randoteam.shrink.ui.licenses.LicensesScreen
import dev.randoteam.shrink.ui.home.HomeScreen
import dev.randoteam.shrink.ui.library.LibraryScreen
import dev.randoteam.shrink.ui.library.LibraryViewModel
import dev.randoteam.shrink.ui.navigation.AppNavigator
import dev.randoteam.shrink.ui.navigation.AppRoute
import dev.randoteam.shrink.ui.navigation.ROOT_TABS
import dev.randoteam.shrink.ui.onboarding.AccessSetupScreen
import dev.randoteam.shrink.ui.onboarding.OnboardingScreen
import dev.randoteam.shrink.ui.plan.PlanScreen
import dev.randoteam.shrink.ui.plan.PlanViewModel
import dev.randoteam.shrink.ui.progress.ProgressScreen
import dev.randoteam.shrink.ui.result.CleanupDialog
import dev.randoteam.shrink.ui.result.ResultScreen
import dev.randoteam.shrink.ui.settings.SettingsScreen
import dev.randoteam.shrink.ui.theme.ShrinkMotion
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

@OptIn(ExperimentalSharedTransitionApi::class)
@Composable
fun ShrinkApp(
    resumeTick: Int,
    openProgressTick: Int = 0,
    initialOpenProgress: Boolean = false,
    settings: AppSettings,
    onSettingsChange: (AppSettings) -> Unit,
) {
    val ctx = LocalContext.current
    val transitionMs = ShrinkMotion.duration(ctx, ShrinkMotion.MEDIUM_MS)
    val navigator = remember {
        AppNavigator(
            when {
                !settings.onboardingDone -> AppRoute.ONBOARDING
                initialOpenProgress -> AppRoute.PROGRESS
                else -> AppRoute.HOME
            },
        )
    }
    val route = navigator.current
    var entries by remember { mutableStateOf<List<MediaEntry>>(emptyList()) }
    var refreshKey by remember { mutableIntStateOf(0) }
    var message by remember { mutableStateOf<String?>(null) }
    val libraryVm = remember { LibraryViewModel(ctx) }
    val planVm = remember { PlanViewModel() }
    val featureDatabase = remember { ShrinkDatabase.build(ctx) }
    val featureProbe = remember { FeatureProbeRepository(ctx, FeatureCache(featureDatabase.mediaFeatureDao())) }
    val historyRepo = remember(featureDatabase) { JobHistoryRepository(featureDatabase.jobHistoryDao()) }
    var compareRequest by remember { mutableStateOf<CompareRequest?>(null) }
    DisposableEffect(Unit) {
        onDispose { featureDatabase.close() }
    }
    LaunchedEffect(Unit) {
        withContext(Dispatchers.IO) {
            // G5.3: откалиброванные таблицы из asset применяются к estimate/preflight FFI.
            runCatching { CoreBridge.loadCalibrationAsset(ctx) }
            if (!ConversionState.state.value.running) {
                runCatching { historyRepo.recoverInterrupted() }
                runCatching { StagingCleanup.cleanStaging(ctx) }
            }
            StartupRecovery.completed = true
        }
    }
    val retryFailed: (List<MediaEntry>) -> Unit = { list ->
        val count = libraryVm.selectOnly(list.map { it.id }.toSet())
        if (count > 0) {
            navigator.switchTab(AppRoute.PLAN)
        } else {
            message = AppText.str(R.string.l10n_0051)
        }
    }

    LaunchedEffect(openProgressTick) {
        if (openProgressTick > 0) navigator.switchTab(AppRoute.PROGRESS)
    }
    LaunchedEffect(refreshKey, resumeTick) {
        val loaded = withContext(Dispatchers.IO) { MediaRepository.load(ctx) }
        entries = loaded
        libraryVm.setEntries(loaded, loaded = true)
    }
    val selectedIds = libraryVm.selectedIds
    val selected = entries.filter { it.id in selectedIds }

    // Детекция дополнений для выбранных файлов при открытии плана; кэш Room + probe_features.
    // G5.5: batch с прогрессом и отменой, частичные результаты не теряются.
    LaunchedEffect(selectedIds, route, entries, planVm.probeRetryTick) {
        if (route == AppRoute.PLAN && selected.isNotEmpty()) {
            planVm.beginProbe(selected.size)
            val results = withContext(Dispatchers.IO) {
                val mainHandler = Handler(Looper.getMainLooper())
                featureProbe.probeBatch(
                    selected,
                    onProgress = { done, total ->
                        mainHandler.post { planVm.updateProbeProgress(done, total) }
                    },
                    isCancelled = { planVm.isProbeCancelled() },
                )
            }
            planVm.applyProbeResults(results, settings.defaultPhotoPolicy)
        } else if (route == AppRoute.PLAN && selected.isEmpty()) {
            planVm.featuresLoading = false
            planVm.probeDone = 0
            planVm.probeTotal = 0
            planVm.probeCancelled = false
        }
    }

    BackHandler(enabled = route != AppRoute.ONBOARDING && !route.isRootTab) {
        navigator.back()
    }

    Scaffold(
        topBar = {
            if (route.isRootTab) {
                Column {
                    Text(
                        "Shrink",
                        modifier = Modifier.padding(start = 16.dp, top = 10.dp, bottom = 4.dp),
                        style = MaterialTheme.typography.headlineSmall,
                        fontWeight = FontWeight.Bold,
                    )
                    TabRow(selectedTabIndex = ROOT_TABS.indexOf(route).coerceAtLeast(0)) {
                        ROOT_TABS.forEach { tab ->
                            Tab(
                                selected = route == tab,
                                onClick = { navigator.switchTab(tab) },
                                text = { Text(tab.title, fontSize = 12.sp) },
                            )
                        }
                    }
                }
            } else {
                Row(
                    modifier = Modifier.fillMaxWidth().padding(8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    if (route != AppRoute.ONBOARDING) {
                        TextButton(onClick = { if (!navigator.back()) navigator.switchTab(AppRoute.HOME) }) {
                            Text(AppText.str(R.string.l10n_0052))
                        }
                    }
                    Text(route.title, style = MaterialTheme.typography.titleLarge, modifier = Modifier.weight(1f))
                }
            }
        },
    ) { padding ->
        SharedTransitionLayout(modifier = Modifier.fillMaxSize()) {
            AnimatedContent(
                targetState = route,
                transitionSpec = {
                    if (transitionMs <= 0) {
                        ContentTransform(EnterTransition.None, ExitTransition.None)
                    } else {
                        (fadeIn(tween(transitionMs)) + slideInHorizontally(tween(transitionMs)) { it / 12 }) togetherWith
                            (fadeOut(tween(transitionMs)) + slideOutHorizontally(tween(transitionMs)) { -it / 12 })
                    }
                },
                label = "shrink-route",
            ) { targetRoute ->
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .sharedBounds(
                            sharedContentState = rememberSharedContentState(key = "screen-surface"),
                            animatedVisibilityScope = this,
                        )
                        .padding(padding),
                    contentAlignment = Alignment.TopCenter,
                ) {
                    Box(
                        modifier = Modifier
                            .widthIn(max = if (targetRoute == AppRoute.LIBRARY) 1440.dp else 960.dp)
                            .fillMaxSize(),
                    ) {
                    when (targetRoute) {
                        AppRoute.ONBOARDING -> OnboardingScreen(
                            onOpenAccessSetup = { navigator.navigate(AppRoute.ACCESS_SETUP) },
                            onContinueScoped = {
                                onSettingsChange(settings.copy(onboardingDone = true))
                                navigator.clearTo(AppRoute.HOME)
                            },
                        )
                        AppRoute.HOME -> Column(
                            modifier = Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp),
                        ) {
                            HomeScreen(
                                context = ctx,
                                resumeTick = resumeTick,
                                entries = entries,
                                onOpenLibrary = { navigator.switchTab(AppRoute.LIBRARY) },
                                onOpenSettings = { navigator.switchTab(AppRoute.SETTINGS) },
                                onRefresh = { refreshKey++ },
                                onOpenAccessSetup = { navigator.navigate(AppRoute.ACCESS_SETUP) },
                                onOpenHistory = { navigator.navigate(AppRoute.HISTORY) },
                            )
                        }
                        AppRoute.LIBRARY -> LibraryScreen(
                            viewModel = libraryVm,
                            onRefresh = { refreshKey++ },
                            onOpenPlan = { navigator.switchTab(AppRoute.PLAN) },
                        )
                        AppRoute.PLAN -> Column(
                            modifier = Modifier.fillMaxSize().verticalScroll(rememberScrollState()),
                        ) {
                            PlanScreen(
                                context = ctx,
                                resumeTick = resumeTick,
                                selected = selected,
                                settings = settings,
                                viewModel = planVm,
                                onSettingsChange = onSettingsChange,
                                onExcludeFiles = { libraryVm.excludeIds(it) },
                                onStart = { list ->
                                    val plan = ConversionPlan(list, planVm.photoCfg, planVm.videoCfg, settings, planVm.featurePolicies)
                                    ConversionState.plan = plan
                                    ConversionState.reset(plan)
                                    val intent = Intent(ctx, ConversionService::class.java).setAction(ConversionService.ACTION_START)
                                    try {
                                        ctx.startForegroundService(intent)
                                        navigator.switchTab(AppRoute.PROGRESS)
                                    } catch (e: Exception) {
                                        message = AppText.str(R.string.l10n_0053, e.message)
                                    }
                                },
                            )
                        }
                        AppRoute.PROGRESS -> Column(
                            modifier = Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp),
                        ) {
                            ProgressScreen(
                                ctx,
                                onOpenPlan = { navigator.switchTab(AppRoute.PLAN) },
                                onOpenLibrary = { navigator.switchTab(AppRoute.LIBRARY) },
                                onOpenResult = { navigator.navigate(AppRoute.RESULT) },
                            )
                        }
                        AppRoute.RESULT -> {
                            val snap = ConversionState.state.value
                            val plan = ConversionState.plan
                            var showCleanup by remember { mutableStateOf(false) }
                            val estimates = remember(snap.finished, plan) {
                                plan?.let { p ->
                                    CoreBridge.estimateSelection(
                                        p.entries.filter { it.kind == MediaKind.PHOTO },
                                        p.entries.filter { it.kind == MediaKind.VIDEO },
                                        p.photo, p.video, p.featurePolicies,
                                    )
                                }
                            }
                            ResultScreen(
                                snapshot = snap,
                                estimates = estimates,
                                onOpenLibrary = { navigator.switchTab(AppRoute.LIBRARY) },
                                onOpenPlan = { navigator.switchTab(AppRoute.PLAN) },
                                onOpenHistory = { navigator.navigate(AppRoute.HISTORY) },
                                onCompare = { mediaId, entry ->
                                    val item = snap.items.firstOrNull { it.entry.id == mediaId }
                                    val outputUri = item?.outputUri
                                    if (outputUri == null) {
                                        message = AppText.str(R.string.l10n_0054)
                                    } else {
                                        val cfg = ConversionState.plan
                                        val outFormat = if (entry.kind == MediaKind.PHOTO) cfg?.photo?.codec?.ext ?: entry.format else cfg?.video?.container?.ext ?: entry.format
                                        val outMime = if (entry.kind == MediaKind.PHOTO) cfg?.photo?.codec?.mime ?: entry.mime else cfg?.video?.container?.mime ?: entry.mime
                                        compareRequest = CompareRequest(entry, outputUri, item.outputBytes, outFormat, outMime)
                                        navigator.navigate(AppRoute.COMPARE)
                                    }
                                },
                                onRetry = retryFailed,
                                onCleanup = { showCleanup = true },
                            )
                            if (showCleanup) {
                                CleanupDialog(
                                    snapshot = snap,
                                    allEntries = libraryVm.entries,
                                    onCompleted = { outcome ->
                                        showCleanup = false
                                        message = outcome.summary
                                        if (outcome.deletedAny) refreshKey++
                                    },
                                    onDismiss = { showCleanup = false },
                                )
                            }
                        }
                        AppRoute.HISTORY -> HistoryScreen(
                            repository = historyRepo,
                            resumeTick = resumeTick,
                            onRetry = retryFailed,
                            modifier = Modifier.fillMaxSize(),
                        )
                        AppRoute.SETTINGS -> Column(
                            modifier = Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp),
                        ) {
                            SettingsScreen(
                                context = ctx,
                                resumeTick = resumeTick,
                                settings = settings,
                                onChange = onSettingsChange,
                                onOpenAccessSetup = { navigator.navigate(AppRoute.ACCESS_SETUP) },
                                onOpenLicenses = { navigator.navigate(AppRoute.LICENSES) },
                            )
                        }
                        AppRoute.ACCESS_SETUP -> AccessSetupScreen(
                            resumeTick = resumeTick,
                            firstRun = !settings.onboardingDone,
                            onDone = {
                                if (!settings.onboardingDone) {
                                    onSettingsChange(settings.copy(onboardingDone = true))
                                    navigator.clearTo(AppRoute.HOME)
                                } else {
                                    if (!navigator.back()) navigator.switchTab(AppRoute.HOME)
                                }
                            },
                        )
                        AppRoute.LICENSES -> Column(
                            modifier = Modifier.fillMaxSize().verticalScroll(rememberScrollState()),
                        ) {
                            LicensesScreen()
                        }
                        AppRoute.COMPARE -> CompareScreen(request = compareRequest, context = ctx)
                    }
                    }
                }
            }
        }
    }
    message?.let { msg ->
        AlertDialog(
            onDismissRequest = { message = null },
            title = { Text("Shrink") },
            text = { Text(msg) },
            confirmButton = { TextButton(onClick = { message = null }) { Text(AppText.str(R.string.l10n_0055)) } },
        )
    }
}
