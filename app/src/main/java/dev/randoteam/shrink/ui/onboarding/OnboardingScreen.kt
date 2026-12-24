package dev.randoteam.shrink.ui.onboarding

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
import androidx.compose.ui.Modifier
import dev.randoteam.shrink.ui.components.ShrinkCard
import dev.randoteam.shrink.ui.theme.ShrinkSpacing
import dev.randoteam.shrink.AppText
import dev.randoteam.shrink.R

/** Онбординг первого запуска (шаг 27): объясняет локальность, доступы и scoped fallback. */
@Composable
fun OnboardingScreen(
    onOpenAccessSetup: () -> Unit,
    onContinueScoped: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier = modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(ShrinkSpacing.md),
        verticalArrangement = Arrangement.spacedBy(ShrinkSpacing.sm),
    ) {
        Text("Shrink", style = MaterialTheme.typography.displaySmall)
        Text(
            AppText.str(R.string.l10n_0353),
            style = MaterialTheme.typography.bodyLarge,
        )
        ShrinkCard {
            Text(AppText.str(R.string.l10n_0354), style = MaterialTheme.typography.titleMedium)
            Spacer(Modifier.height(ShrinkSpacing.xs))
            Text(AppText.str(R.string.l10n_0355))
            Text(AppText.str(R.string.l10n_0356))
            Text(AppText.str(R.string.l10n_0357))
            Text(AppText.str(R.string.l10n_0358))
        }
        ShrinkCard {
            Text(AppText.str(R.string.l10n_0359), style = MaterialTheme.typography.titleMedium)
            Spacer(Modifier.height(ShrinkSpacing.xs))
            Text(AppText.str(R.string.l10n_0360))
        }
        Row(horizontalArrangement = Arrangement.spacedBy(ShrinkSpacing.xs), modifier = Modifier.fillMaxWidth()) {
            Button(onClick = onOpenAccessSetup, modifier = Modifier.weight(1f)) { Text(AppText.str(R.string.l10n_0228)) }
            OutlinedButton(onClick = onContinueScoped, modifier = Modifier.weight(1f)) { Text(AppText.str(R.string.l10n_0361)) }
        }
    }
}
