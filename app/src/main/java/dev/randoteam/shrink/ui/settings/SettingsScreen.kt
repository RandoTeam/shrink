package dev.randoteam.shrink.ui.settings

import android.Manifest
import android.content.Context
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.randoteam.shrink.AppSettings
import dev.randoteam.shrink.FeaturePolicy
import dev.randoteam.shrink.OutputLayoutMode
import dev.randoteam.shrink.R
import dev.randoteam.shrink.permissions.AccessManager
import dev.randoteam.shrink.ui.components.ShrinkCard
import dev.randoteam.shrink.ui.theme.ShrinkSpacing
import dev.randoteam.shrink.AppText

/** Настройки приложения (шаги 27/33/37/38/45): доступы, назначение, SoC/поток, температура, раскладка, тема. */
@Composable
fun SettingsScreen(
    context: Context,
    resumeTick: Int,
    settings: AppSettings,
    onChange: (AppSettings) -> Unit,
    onOpenAccessSetup: () -> Unit,
    onOpenLicenses: () -> Unit,
    modifier: Modifier = Modifier,
) {
    var localRefresh by remember { mutableIntStateOf(0) }
    val status = remember(resumeTick, localRefresh) { AccessManager.status(context) }
    var notice by remember { mutableStateOf<String?>(null) }
    val mediaLauncher = rememberLauncherForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) { localRefresh++ }
    val notifLauncher = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { localRefresh++ }

    Column(modifier = modifier.fillMaxWidth().padding(ShrinkSpacing.md), verticalArrangement = Arrangement.spacedBy(ShrinkSpacing.sm)) {
        Text(AppText.str(R.string.l10n_0512), style = MaterialTheme.typography.titleLarge)
        OutlinedButton(onClick = onOpenAccessSetup, modifier = Modifier.fillMaxWidth()) {
            Text(AppText.str(R.string.l10n_0513))
        }
        notice?.let { Text(it, color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodySmall) }

        OutputFolderPicker(settings = settings, onSettingsChange = onChange)
        SocPanel(settings = settings, onChange = onChange, resumeTick = resumeTick, context = context)
        ThermalSettings(settings = settings, onChange = onChange, resumeTick = resumeTick, context = context)

        ShrinkCard {
            Text(AppText.str(R.string.l10n_0514), style = MaterialTheme.typography.titleMedium)
            Text(AppText.str(R.string.l10n_0515, if (status.allFiles) AppText.str(R.string.l10n_0216) else AppText.str(R.string.l10n_0220), if (status.readImages || status.readVideo) AppText.str(R.string.l10n_0590) else if (status.userSelectedVisual) AppText.str(R.string.l10n_0219) else AppText.str(R.string.l10n_0591)), style = MaterialTheme.typography.bodyMedium)
            Text(AccessManager.scopedGuidance(status), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            Text(stringResource(R.string.access_all_files_rationale), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            Text(AppText.str(R.string.l10n_0516, if (status.notificationsGranted) AppText.str(R.string.l10n_0222) else AppText.str(R.string.l10n_0223), if (status.batteryOptimizationIgnored) AppText.str(R.string.l10n_0225) else AppText.str(R.string.l10n_0226)), style = MaterialTheme.typography.bodyMedium)
            Row(horizontalArrangement = Arrangement.spacedBy(ShrinkSpacing.xs), modifier = Modifier.fillMaxWidth()) {
                OutlinedButton(onClick = {
                    if (!AccessManager.startAllFilesSettings(context)) notice = AppText.str(R.string.l10n_0517)
                }, modifier = Modifier.weight(1f)) { Text(AppText.str(R.string.l10n_0215)) }
                OutlinedButton(onClick = {
                    mediaLauncher.launch(arrayOf(Manifest.permission.READ_MEDIA_IMAGES, Manifest.permission.READ_MEDIA_VIDEO, Manifest.permission.READ_MEDIA_VISUAL_USER_SELECTED))
                }, modifier = Modifier.weight(1f)) { Text(AppText.str(R.string.l10n_0218)) }
            }
            Row(horizontalArrangement = Arrangement.spacedBy(ShrinkSpacing.xs), modifier = Modifier.fillMaxWidth()) {
                if (!status.notificationsGranted) {
                    OutlinedButton(onClick = { notifLauncher.launch(Manifest.permission.POST_NOTIFICATIONS) }, modifier = Modifier.weight(1f)) { Text(AppText.str(R.string.l10n_0221)) }
                }
                OutlinedButton(onClick = {
                    if (!AccessManager.startBatterySettings(context)) notice = AppText.str(R.string.l10n_0346)
                }, enabled = !status.batteryOptimizationIgnored, modifier = Modifier.weight(1f)) { Text(if (status.batteryOptimizationIgnored) AppText.str(R.string.l10n_0518) else AppText.str(R.string.l10n_0519)) }
            }
            Row(horizontalArrangement = Arrangement.spacedBy(ShrinkSpacing.xs)) {
                OutlinedButton(onClick = { localRefresh++ }) { Text(AppText.str(R.string.l10n_0520)) }
                OutlinedButton(onClick = {
                    if (!AccessManager.startAppDetails(context)) notice = AppText.str(R.string.l10n_0349)
                }) { Text(AppText.str(R.string.l10n_0350)) }
            }
            status.let { }
        }

        ShrinkCard {
            Text(AppText.str(R.string.l10n_0521), style = MaterialTheme.typography.titleMedium)
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(AppText.str(R.string.l10n_0522), modifier = Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium)
                Switch(
                    checked = settings.chargingOnly,
                    onCheckedChange = { onChange(settings.copy(chargingOnly = it)) },
                    modifier = Modifier.semantics { contentDescription = AppText.str(R.string.l10n_0523) },
                )
            }
            Text(AppText.str(R.string.l10n_0524), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }

        ShrinkCard {
            Text(AppText.str(R.string.l10n_0525), style = MaterialTheme.typography.titleMedium)
            Row(horizontalArrangement = Arrangement.spacedBy(ShrinkSpacing.xxs)) {
                OutputLayoutMode.entries.forEach { mode ->
                    FilterChip(
                        selected = settings.layoutMode == mode,
                        onClick = { onChange(settings.copy(layoutMode = mode)) },
                        label = { Text(mode.title) },
                    )
                }
            }
            Text(AppText.str(R.string.l10n_0526), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            Text(AppText.str(R.string.l10n_0527), style = MaterialTheme.typography.titleSmall)
            Row(horizontalArrangement = Arrangement.spacedBy(ShrinkSpacing.xs)) {
                FeaturePolicy.entries.forEach { policy ->
                    FilterChip(
                        selected = settings.defaultPhotoPolicy == policy,
                        onClick = { onChange(settings.copy(defaultPhotoPolicy = policy)) },
                        label = { Text(if (policy == FeaturePolicy.PRESERVE) AppText.str(R.string.l10n_0528) else AppText.str(R.string.l10n_0529)) },
                        modifier = Modifier.semantics { contentDescription = if (policy == FeaturePolicy.PRESERVE) AppText.str(R.string.l10n_0530) else AppText.str(R.string.l10n_0531) },
                    )
                }
            }
            Text(
                if (settings.defaultPhotoPolicy == FeaturePolicy.REMOVE)
                    AppText.str(R.string.l10n_0532)
                else AppText.str(R.string.l10n_0533),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Text(AppText.str(R.string.l10n_0534), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }

        ShrinkCard {
            Text(AppText.str(R.string.l10n_0535), style = MaterialTheme.typography.titleMedium)
            Row(horizontalArrangement = Arrangement.spacedBy(ShrinkSpacing.xs)) {
                FilterChip(selected = settings.darkTheme == null, onClick = { onChange(settings.copy(darkTheme = null)) }, label = { Text(AppText.str(R.string.l10n_0536)) })
                FilterChip(selected = settings.darkTheme == false, onClick = { onChange(settings.copy(darkTheme = false)) }, label = { Text(AppText.str(R.string.l10n_0537)) })
                FilterChip(selected = settings.darkTheme == true, onClick = { onChange(settings.copy(darkTheme = true)) }, label = { Text(AppText.str(R.string.l10n_0538)) })
            }
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(AppText.str(R.string.l10n_0539), modifier = Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium)
                Switch(
                    checked = settings.dynamicColor,
                    onCheckedChange = { onChange(settings.copy(dynamicColor = it)) },
                    modifier = Modifier.semantics { contentDescription = AppText.str(R.string.l10n_0540) },
                )
            }
            Text(AppText.str(R.string.l10n_0541), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }

        OutlinedButton(onClick = onOpenLicenses, modifier = Modifier.fillMaxWidth()) { Text(AppText.str(R.string.l10n_0542)) }
        OutlinedButton(onClick = { localRefresh++ }, modifier = Modifier.fillMaxWidth()) { Text(AppText.str(R.string.l10n_0543)) }
        Spacer(Modifier.height(ShrinkSpacing.xs))
        Text(AppText.str(R.string.l10n_0544), fontSize = 12.sp)
    }
}
