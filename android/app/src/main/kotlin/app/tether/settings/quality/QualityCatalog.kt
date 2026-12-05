package app.tether.settings.quality

import androidx.annotation.StringRes
import app.tether.R

/**
 * One numeric limit a rule reads. [defaultLimit] mirrors `Thresholds::default` in the core, and
 * [unitRes] names the unit shown after the number.
 */
data class ThresholdSpec(
    val key: String,
    val defaultLimit: Int,
    @StringRes val unitRes: Int,
)

/** The display text for one rule, and the limit it reads, if any. */
data class RuleText(
    @StringRes val nameRes: Int,
    @StringRes val descriptionRes: Int,
    val threshold: ThresholdSpec? = null,
)

/**
 * The text and limits for the built-in rules. A rule the core lists but this catalog does not
 * know is shown by its id, with no limit.
 */
object QualityCatalog {
    /** The lowest limit the core accepts. */
    const val MIN_LIMIT = 1

    /** The highest limit the core accepts. */
    const val MAX_LIMIT = 10_000

    private val lineLimit =
        ThresholdSpec(
            key = "file_lines",
            defaultLimit = 400,
            unitRes = R.string.quality_unit_lines,
        )
    private val functionLimit =
        ThresholdSpec(
            key = "function_lines",
            defaultLimit = 50,
            unitRes = R.string.quality_unit_lines,
        )
    private val nestingLimit =
        ThresholdSpec(
            key = "nesting",
            defaultLimit = 3,
            unitRes = R.string.quality_unit_levels,
        )
    private val parameterLimit =
        ThresholdSpec(
            key = "parameters",
            defaultLimit = 5,
            unitRes = R.string.quality_unit_parameters,
        )
    private val fieldLimit =
        ThresholdSpec(
            key = "struct_fields",
            defaultLimit = 12,
            unitRes = R.string.quality_unit_fields,
        )
    private val duplicateLimit =
        ThresholdSpec(
            key = "duplicate_lines",
            defaultLimit = 10,
            unitRes = R.string.quality_unit_lines,
        )

    private val limitedRules: Map<String, RuleText> =
        mapOf(
            plain(
                "smell.function_length",
                R.string.quality_rule_function_length_name,
                R.string.quality_rule_function_length_desc,
                functionLimit,
            ),
            plain(
                "smell.nesting_depth",
                R.string.quality_rule_nesting_depth_name,
                R.string.quality_rule_nesting_depth_desc,
                nestingLimit,
            ),
            plain(
                "smell.parameter_count",
                R.string.quality_rule_parameter_count_name,
                R.string.quality_rule_parameter_count_desc,
                parameterLimit,
            ),
            plain(
                "smell.file_length",
                R.string.quality_rule_file_length_name,
                R.string.quality_rule_file_length_desc,
                lineLimit,
            ),
            plain(
                "smell.large_type",
                R.string.quality_rule_large_type_name,
                R.string.quality_rule_large_type_desc,
                fieldLimit,
            ),
            plain(
                "smell.duplicate_block",
                R.string.quality_rule_duplicate_block_name,
                R.string.quality_rule_duplicate_block_desc,
                duplicateLimit,
            ),
        )

    private val plainSmellRules: Map<String, RuleText> =
        mapOf(
            plain(
                "smell.dead_code",
                R.string.quality_rule_dead_code_name,
                R.string.quality_rule_dead_code_desc,
            ),
            plain(
                "smell.commented_out_code",
                R.string.quality_rule_commented_out_code_name,
                R.string.quality_rule_commented_out_code_desc,
            ),
            plain(
                "smell.magic_number",
                R.string.quality_rule_magic_number_name,
                R.string.quality_rule_magic_number_desc,
            ),
            plain(
                "smell.swallowed_error",
                R.string.quality_rule_swallowed_error_name,
                R.string.quality_rule_swallowed_error_desc,
            ),
            plain(
                "smell.debug_print",
                R.string.quality_rule_debug_print_name,
                R.string.quality_rule_debug_print_desc,
            ),
            plain(
                "smell.todo_without_issue",
                R.string.quality_rule_todo_without_issue_name,
                R.string.quality_rule_todo_without_issue_desc,
            ),
        )

    private val plainSlopRules: Map<String, RuleText> =
        mapOf(
            plain(
                "slop.restating_comment",
                R.string.quality_rule_restating_comment_name,
                R.string.quality_rule_restating_comment_desc,
            ),
            plain(
                "slop.placeholder_body",
                R.string.quality_rule_placeholder_body_name,
                R.string.quality_rule_placeholder_body_desc,
            ),
            plain(
                "slop.unknown_import",
                R.string.quality_rule_unknown_import_name,
                R.string.quality_rule_unknown_import_desc,
            ),
            plain(
                "slop.broad_catch",
                R.string.quality_rule_broad_catch_name,
                R.string.quality_rule_broad_catch_desc,
            ),
            plain(
                "slop.unused_added_function",
                R.string.quality_rule_unused_added_function_name,
                R.string.quality_rule_unused_added_function_desc,
            ),
            plain(
                "slop.generic_name",
                R.string.quality_rule_generic_name_name,
                R.string.quality_rule_generic_name_desc,
            ),
            plain(
                "slop.banned_word_identifier",
                R.string.quality_rule_banned_word_identifier_name,
                R.string.quality_rule_banned_word_identifier_desc,
            ),
            plain(
                "slop.emoji_in_log",
                R.string.quality_rule_emoji_in_log_name,
                R.string.quality_rule_emoji_in_log_desc,
            ),
            plain(
                "slop.test_constant_assertion",
                R.string.quality_rule_test_constant_assertion_name,
                R.string.quality_rule_test_constant_assertion_desc,
            ),
            plain(
                "slop.test_without_assertion",
                R.string.quality_rule_test_without_assertion_name,
                R.string.quality_rule_test_without_assertion_desc,
            ),
            plain(
                "slop.test_removed_or_skipped",
                R.string.quality_rule_test_removed_or_skipped_name,
                R.string.quality_rule_test_removed_or_skipped_desc,
            ),
            plain(
                "slop.test_mocks_unit_under_test",
                R.string.quality_rule_test_mocks_unit_under_test_name,
                R.string.quality_rule_test_mocks_unit_under_test_desc,
            ),
            plain(
                "slop.test_snapshot_without_change",
                R.string.quality_rule_test_snapshot_without_change_name,
                R.string.quality_rule_test_snapshot_without_change_desc,
            ),
        )

    private val texts: Map<String, RuleText> = limitedRules + plainSmellRules + plainSlopRules

    /** The text for [ruleId], or null when the catalog does not know the rule. */
    fun textFor(ruleId: String): RuleText? = texts[ruleId]

    private fun plain(
        ruleId: String,
        @StringRes nameRes: Int,
        @StringRes descriptionRes: Int,
        threshold: ThresholdSpec? = null,
    ): Pair<String, RuleText> = ruleId to RuleText(nameRes, descriptionRes, threshold)
}
