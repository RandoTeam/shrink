package dev.randoteam.shrink.ui.onboarding

import android.Manifest
import android.content.Context
import android.content.Intent
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import dev.randoteam.shrink.R
import dev.randoteam.shrink.permissions.AccessManager
import dev.randoteam.shrink.ui.components.ShrinkCard
import dev.randoteam.shrink.ui.components.StatusBadge
import dev.randoteam.shrink.ui.theme.ShrinkSpacing
import dev.randoteam.shrink.AppText

/**
 * Экран доступов (шаги 27/32/45): статусы перечитываются при возврате в приложение,
 * системные экраны открываются только по нажатию, у каждого запроса есть обоснование.
 */
@Composable
fun AccessSetupScreen(
    context: Context = LocalContext.current,
    resumeTick: Int,
    firstRun: Boolean = false,
    onDone: () -> Unit,
    modifier: Modifier = Modifier,
) {
    var localRefresh by remember { mutableIntStateOf(0) }
    // resumeTick и localRefresh заставляют перечитать статусы после системных экранов/диалогов.
    val status = remember(resumeTick, localRefresh) { AccessManager.status(context) }
    var notice by remember { mutableStateOf<String?>(null) }

    val mediaLauncher = rememberLauncherForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) {
        localRefresh++
    }
    val notifLauncher = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) {
        localRefresh++
    }
    val photoPickerLauncher = rememberLauncherForActivityResult(ActivityResultContracts.PickMultipleVisualMedia(50)) { uris ->
        notice = if (uris.isEmpty()) AppText.str(R.string.l10n_0319) else AppText.str(R.string.l10n_0320, uris.size)
    }
    val safTreeLauncher = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri ->
        if (uri != null) {
            try {
                context.contentResolver.takePersistableUriPermission(
                    uri,
                    Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION,
                )
            } catch (_: SecurityException) {
            }
            notice = AppText.str(R.string.l10n_0321, uri)
        } else {
            notice = AppText.str(R.string.l10n_0322)
        }
    }

    Column(
        modifier = modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(ShrinkSpacing.md),
        verticalArrangement = Arrangement.spacedBy(ShrinkSpacing.sm),
    ) {
        if (firstRun) {
            Text(AppText.str(R.string.l10n_0323), style = MaterialTheme.typography.headlineSmall)
            Text(AppText.str(R.string.l10n_0324), style = MaterialTheme.typography.bodyMedium)
        }
        notice?.let {
            Text(it, color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodyMedium)
        }

        ShrinkCard {
            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                Text(AppText.str(R.string.l10n_0325), style = MaterialTheme.typography.titleMedium)
                StatusBadge(if (status.allFiles) AppText.str(R.string.l10n_0326) else AppText.str(R.string.l10n_0327), emphasized = status.allFiles)
            }
            Spacer(Modifier.height(ShrinkSpacing.xxs))
            Text(stringResource(R.string.access_all_files_rationale), style = MaterialTheme.typography.bodyMedium)
            Spacer(Modifier.height(ShrinkSpacing.xs))
            Text(
                if (status.allFiles) AppText.str(R.string.l10n_0328)
                else AppText.str(R.string.l10n_0329),
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Spacer(Modifier.height(ShrinkSpacing.xs))
            Row(horizontalArrangement = Arrangement.spacedBy(ShrinkSpacing.xs)) {
                Button(onClick = {
                    if (!AccessManager.startAllFilesSettings(context)) {
                        notice = AppText.str(R.string.l10n_0330)
                    }
                }, modifier = Modifier.weight(1f)) { Text(if (status.allFiles) AppText.str(R.string.l10n_0331) else AppText.str(R.string.l10n_0332)) }
                OutlinedButton(onClick = { localRefresh++ }, modifier = Modifier.weight(1f)) { Text(AppText.str(R.string.l10n_0333)) }
            }
        }

        ShrinkCard {
            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                Text(AppText.str(R.string.l10n_0334), style = MaterialTheme.typography.titleMedium)
                StatusBadge(
                    if (status.readImages || status.readVideo) AppText.str(R.string.l10n_0326) else if (status.userSelectedVisual) AppText.str(R.string.l10n_0335) else AppText.str(R.string.l10n_0327),
                    emphasized = status.readImages || status.readVideo,
                )
            }
            Spacer(Modifier.height(ShrinkSpacing.xxs))
            Text(
                AppText.str(R.string.l10n_0336) +
                    AppText.str(R.string.l10n_0337),
                style = MaterialTheme.typography.bodyMedium,
            )
            Spacer(Modifier.height(ShrinkSpacing.xs))
            OutlinedButton(onClick = {
                mediaLauncher.launch(arrayOf(
                    Manifest.permission.READ_MEDIA_IMAGES,
                    Manifest.permission.READ_MEDIA_VIDEO,
                    Manifest.permission.READ_MEDIA_VISUAL_USER_SELECTED,
                ))
            }, modifier = Modifier.fillMaxWidth()) { Text(AppText.str(R.string.l10n_0338)) }
            Spacer(Modifier.height(ShrinkSpacing.xs))
            Row(horizontalArrangement = Arrangement.spacedBy(ShrinkSpacing.xs)) {
                OutlinedButton(onClick = { photoPickerLauncher.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageAndVideo)) }, modifier = Modifier.weight(1f)) {
                    Text("Photo Picker")
                }
                OutlinedButton(onClick = { safTreeLauncher.launch(null) }, modifier = Modifier.weight(1f)) {
                    Text(AppText.str(R.string.l10n_0339))
                }
            }
            Text(AppText.str(R.string.l10n_0340), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }

        ShrinkCard {
            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                Text(AppText.str(R.string.l10n_0221), style = MaterialTheme.typography.titleMedium)
                StatusBadge(if (status.notificationsGranted) AppText.str(R.string.l10n_0326) else AppText.str(R.string.l10n_0327), emphasized = status.notificationsGranted)
            }
            Spacer(Modifier.height(ShrinkSpacing.xxs))
            Text(stringResource(R.string.access_notifications_rationale), style = MaterialTheme.typography.bodyMedium)
            Spacer(Modifier.height(ShrinkSpacing.xs))
            Row(horizontalArrangement = Arrangement.spacedBy(ShrinkSpacing.xs)) {
                if (!status.notificationsGranted) {
                    Button(onClick = { notifLauncher.launch(Manifest.permission.POST_NOTIFICATIONS) }, modifier = Modifier.weight(1f)) {
                        Text(AppText.str(R.string.l10n_0341))
                    }
                }
                OutlinedButton(onClick = {
                    if (!AccessManager.startNotificationSettings(context)) notice = AppText.str(R.string.l10n_0342)
                }, modifier = Modifier.weight(1f)) { Text(AppText.str(R.string.l10n_0343)) }
            }
        }

        ShrinkCard {
            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                Text(AppText.str(R.string.l10n_0224), style = MaterialTheme.typography.titleMedium)
                StatusBadge(if (status.batteryOptimizationIgnored) AppText.str(R.string.l10n_0344) else AppText.str(R.string.l10n_0345), emphasized = status.batteryOptimizationIgnored)
            }
            Spacer(Modifier.height(ShrinkSpacing.xxs))
            Text(stringResource(R.string.access_battery_rationale), style = MaterialTheme.typography.bodyMedium)
            Spacer(Modifier.height(ShrinkSpacing.xs))
            Row(horizontalArrangement = Arrangement.spacedBy(ShrinkSpacing.xs)) {
                Button(onClick = {
                    if (!AccessManager.startBatterySettings(context)) notice = AppText.str(R.string.l10n_0346)
                }, enabled = !status.batteryOptimizationIgnored, modifier = Modifier.weight(1f)) {
                    Text(if (status.batteryOptimizationIgnored) AppText.str(R.string.l10n_0347) else AppText.str(R.string.l10n_0348))
                }
                OutlinedButton(onClick = {
                    if (!AccessManager.startAppDetails(context)) notice = AppText.str(R.string.l10n_0349)
                }, modifier = Modifier.weight(1f)) { Text(AppText.str(R.string.l10n_0350)) }
            }
        }

        Text(AccessManager.scopedGuidance(status), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
        Spacer(Modifier.height(ShrinkSpacing.xs))
        Button(onClick = onDone, modifier = Modifier.fillMaxWidth()) {
            Text(if (firstRun) AppText.str(R.string.l10n_0351) else AppText.str(R.string.l10n_0352))
        }
    }
}
