package dev.randoteam.shrink.ui.licenses

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import dev.randoteam.shrink.BuildConfig
import dev.randoteam.shrink.ui.components.ShrinkCard
import dev.randoteam.shrink.ui.theme.ShrinkSpacing
import dev.randoteam.shrink.AppText
import dev.randoteam.shrink.R

data class LicenseEntry(val name: String, val version: String, val license: String, val usage: String)

val SHRINK_LICENSES = listOf(
    LicenseEntry("Shrink", BuildConfig.VERSION_NAME, AppText.str(R.string.l10n_0290), AppText.str(R.string.l10n_0291)),
    LicenseEntry("FFmpeg", "n8.1.2", AppText.str(R.string.l10n_0292), AppText.str(R.string.l10n_0293)),
    LicenseEntry("SVT-AV1", "v3.1.2", "BSD-3-Clause", AppText.str(R.string.l10n_0294)),
    LicenseEntry("libaom", "v3.15.3", "BSD-2-Clause", AppText.str(R.string.l10n_0295)),
    LicenseEntry("libwebp", "v1.6.0", "BSD-3-Clause", AppText.str(R.string.l10n_0296)),
    LicenseEntry(AppText.str(R.string.l10n_0297), "v0.13.0", "BSD-3-Clause", AppText.str(R.string.l10n_0298)),
    LicenseEntry("libjpeg-turbo", "2.1.5.1", "IJG / BSD-3-Clause", AppText.str(R.string.l10n_0299)),
    LicenseEntry("libde265", "v1.0.16", "LGPL-3.0", AppText.str(R.string.l10n_0300)),
    LicenseEntry("libheif", "v1.23.7", "LGPL-3.0", AppText.str(R.string.l10n_0301)),
    LicenseEntry("libavif", "v1.4.2", "BSD-2-Clause", "AVIF decode/probe"),
    LicenseEntry("libultrahdr", "v2.0.2", "Apache-2.0", "Ultra HDR/ProXDR gain map JPEG→JPEG"),
    LicenseEntry("LibRaw", "0.22.3", "LGPL-2.1 / CDDL-1.0", "RAW decode/probe"),
    LicenseEntry("libopus", "v1.6.1", "BSD-3-Clause", AppText.str(R.string.l10n_0302)),
    LicenseEntry(AppText.str(R.string.l10n_0303), "core/Cargo.lock", "MIT / Apache-2.0 / BSD", AppText.str(R.string.l10n_0304)),
    LicenseEntry("UniFFI / JNA", "0.33.0 / 5.19.1", "MPL-2.0 / LGPL-2.1+ / Apache-2.0", AppText.str(R.string.l10n_0305)),
    LicenseEntry("Kotlin, Jetpack Compose, AndroidX, Material 3", "gradle/libs.versions.toml", "Apache-2.0", AppText.str(R.string.l10n_0306)),
    LicenseEntry("Media3", "1.11.2", "Apache-2.0", AppText.str(R.string.l10n_0307)),
    LicenseEntry("Coil", "3.7.0", "Apache-2.0", AppText.str(R.string.l10n_0308)),
    LicenseEntry("Room", "2.8.5", "Apache-2.0", AppText.str(R.string.l10n_0309)),
    LicenseEntry("Roborazzi / Robolectric / KSP", "1.83.0 / 4.18.1 / 2.3.16", "Apache-2.0 / MIT (Robolectric)", AppText.str(R.string.l10n_0310)),
)

/** Экран лицензий и «О приложении» (шаг 45): перечень соответствует docs/licenses.md; сетевых вызовов нет. */
@Composable
fun LicensesScreen(modifier: Modifier = Modifier) {
    Column(
        modifier = modifier.fillMaxWidth().padding(ShrinkSpacing.md),
        verticalArrangement = Arrangement.spacedBy(ShrinkSpacing.sm),
    ) {
        Text("Shrink ${BuildConfig.VERSION_NAME}", style = MaterialTheme.typography.headlineSmall)
        Text(
            AppText.str(R.string.l10n_0311),
            style = MaterialTheme.typography.bodyMedium,
        )
        ShrinkCard {
            Text(AppText.str(R.string.l10n_0312), style = MaterialTheme.typography.titleMedium)
            Text(
                AppText.str(R.string.l10n_0313),
                style = MaterialTheme.typography.bodyMedium,
            )
            Text(
                AppText.str(R.string.l10n_0314),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        SHRINK_LICENSES.forEach { item ->
            ShrinkCard {
                Text(item.name, style = MaterialTheme.typography.titleSmall)
                Text(AppText.str(R.string.l10n_0315, item.version), style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                Text(AppText.str(R.string.l10n_0316, item.license), style = MaterialTheme.typography.bodySmall)
                Text(AppText.str(R.string.l10n_0317, item.usage), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
        }
        Text(
            AppText.str(R.string.l10n_0318),
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}
