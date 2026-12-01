package app.tether.nav

import app.tether.storage.StorageCategory

/**
 * Opens the detail screen of a Storage category. Categories with no detail screen of their own do
 * nothing here, and the Storage screen does not make their rows tappable.
 */
internal fun openStorageCategory(
    nav: TetherNav,
    category: StorageCategory,
) {
    when (category) {
        StorageCategory.Projects -> nav.open(SETTINGS_STORAGE_PROJECTS_ROUTE)
        StorageCategory.Sessions -> nav.open(SETTINGS_STORAGE_HISTORY_ROUTE)
        StorageCategory.RewindData -> nav.open(SETTINGS_STORAGE_REWIND_ROUTE)
        StorageCategory.MemoryVaultSkills -> nav.open(SKILLS_MEMORY_ROUTE)
        StorageCategory.LinuxMode -> nav.open(SETTINGS_STORAGE_LINUX_ROUTE)
        StorageCategory.SandboxPacks -> nav.open(SETTINGS_STORAGE_PACKS_ROUTE)
        StorageCategory.Caches,
        StorageCategory.Keys,
        -> Unit
    }
}
