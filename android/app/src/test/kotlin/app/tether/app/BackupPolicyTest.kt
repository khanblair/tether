package app.tether.app

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/**
 * Android cloud backup and phone-to-phone data transfer stay off in v1 (D52). A restore from the
 * cloud brought back chat history without its projects, checkpoint blobs, or keys. Backup is the
 * in-app, manual, local one (P12-15). These checks read the manifest, so turning the platform
 * backup on again fails here first.
 */
class BackupPolicyTest {
    @Test
    fun the_manifest_turns_platform_backup_off() {
        val manifest = File("src/main/AndroidManifest.xml")
        assertTrue("manifest not found at ${manifest.path}", manifest.isFile)
        val text = manifest.readText()
        assertTrue(text.contains("""android:allowBackup="false""""))
        assertFalse(text.contains("android:dataExtractionRules"))
        assertFalse(text.contains("android:fullBackupContent"))
    }

    @Test
    fun the_old_backup_rule_files_are_gone() {
        assertFalse(File("src/main/res/xml/backup_rules.xml").exists())
        assertFalse(File("src/main/res/xml/data_extraction_rules.xml").exists())
    }
}
