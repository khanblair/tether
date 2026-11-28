package app.tether.shell

import androidx.annotation.PluralsRes
import androidx.annotation.StringRes
import androidx.compose.runtime.Composable
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import app.tether.R
import app.tether.settings.RowText
import app.tether.settings.budgets.dollarsText

/** The words for a row's live state. Null while the row loads or its read failed. */
@Composable
internal fun rowSubtitle(text: RowText): String? =
    when (text) {
        RowText.None -> null
        is RowText.SignedIn -> signedInText(text.login)
        RowText.NotSignedIn -> stringResource(R.string.settings_rows_github_signed_out)
        is RowText.Servers ->
            countText(
                text.count,
                R.string.settings_rows_mcp_none,
                R.plurals.settings_rows_mcp_servers,
            )
        is RowText.Skills ->
            countText(
                text.count,
                R.string.settings_rows_skills_none,
                R.plurals.settings_rows_skills,
            )
        RowText.NoLimits -> stringResource(R.string.settings_rows_budgets_none)
        is RowText.DailyLimit ->
            stringResource(R.string.settings_rows_budgets_daily, dollarsText(text.micros))
        is RowText.SessionLimit ->
            stringResource(R.string.settings_rows_budgets_session, dollarsText(text.micros))
    }

@Composable
private fun signedInText(login: String?): String =
    login?.let { stringResource(R.string.settings_rows_github_signed_in_as, it) }
        ?: stringResource(R.string.settings_rows_github_signed_in)

/** The "none" words for zero, or the plural count for any other number. */
@Composable
private fun countText(
    count: Int,
    @StringRes noneRes: Int,
    @PluralsRes pluralRes: Int,
): String =
    if (count == 0) {
        stringResource(noneRes)
    } else {
        pluralStringResource(pluralRes, count, count)
    }
