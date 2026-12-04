package app.tether.memory

import androidx.annotation.StringRes
import app.tether.R
import app.tether.core.generated.ScanSeverityView
import app.tether.core.generated.SkillsRuntimeException

/** One file shown in the install preview. */
data class SkillInstallFile(
    val path: String,
    val bytes: Long,
    val isScript: Boolean,
)

/** One static-scan finding shown in the install preview. */
data class SkillScanFinding(
    val ruleId: String,
    val severity: ScanSeverityView,
    val path: String,
    val line: Int,
    val message: String,
)

/** The quarantined skill that still needs an explicit approval tap. */
data class SkillInstallPreview(
    val id: String,
    val name: String,
    val description: String,
    val files: List<SkillInstallFile>,
    val findings: List<SkillScanFinding>,
    val canInstall: Boolean,
    val sourceLabel: String,
)

/** Specific install failures so the sheet can explain what the user can do next. */
enum class SkillInstallProblem {
    BadUrl,
    NotGithub,
    TooLarge,
    ScanBlocked,
    NameExists,
    Offline,
    InvalidArchive,
    SeveralSkills,
    NotTrusted,
    Unavailable,
}

class SkillInstallFailure(
    val problem: SkillInstallProblem,
    cause: Throwable? = null,
) : Exception(cause)

@StringRes
fun SkillInstallProblem.messageRes(): Int =
    when (this) {
        SkillInstallProblem.BadUrl -> R.string.skills_install_error_bad_url
        SkillInstallProblem.NotGithub -> R.string.skills_install_error_not_github
        SkillInstallProblem.TooLarge -> R.string.skills_install_error_too_large
        SkillInstallProblem.ScanBlocked -> R.string.skills_install_error_scan_blocked
        SkillInstallProblem.NameExists -> R.string.skills_install_error_name_exists
        SkillInstallProblem.Offline -> R.string.skills_install_error_offline
        SkillInstallProblem.InvalidArchive -> R.string.skills_install_error_invalid_archive
        SkillInstallProblem.SeveralSkills -> R.string.skills_install_error_several_skills
        SkillInstallProblem.NotTrusted -> R.string.skills_install_error_not_trusted
        SkillInstallProblem.Unavailable -> R.string.skills_install_error_unavailable
    }

internal fun SkillsRuntimeException.installProblem(): SkillInstallProblem =
    when (this) {
        is SkillsRuntimeException.InvalidUrl -> SkillInstallProblem.BadUrl
        is SkillsRuntimeException.Download -> SkillInstallProblem.Offline
        is SkillsRuntimeException.Offline -> SkillInstallProblem.Offline
        is SkillsRuntimeException.TooLarge -> SkillInstallProblem.TooLarge
        is SkillsRuntimeException.NotASkill -> SkillInstallProblem.InvalidArchive
        is SkillsRuntimeException.SeveralSkills -> SkillInstallProblem.SeveralSkills
        is SkillsRuntimeException.Blocked -> SkillInstallProblem.ScanBlocked
        is SkillsRuntimeException.NotTrusted -> SkillInstallProblem.NotTrusted
        is SkillsRuntimeException.AlreadyInstalled -> SkillInstallProblem.NameExists
        is SkillsRuntimeException.InvalidPath,
        is SkillsRuntimeException.NotFound,
        is SkillsRuntimeException.InvalidSkill,
        is SkillsRuntimeException.Unavailable,
        -> SkillInstallProblem.Unavailable
    }
