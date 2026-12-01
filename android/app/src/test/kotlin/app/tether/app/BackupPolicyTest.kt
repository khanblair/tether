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
    private val domains = listOf("root", "file", "database", "sharedpref", "external")

    @Test
    fun the_manifest_turns_platform_backup_off() {
        val manifest = File("src/main/AndroidManifest.xml")
        assertTrue("manifest not found at ${manifest.path}", manifest.isFile)
        val text = manifest.readText()
        assertTrue(text.contains("""android:allowBackup="false""""))
        assertTrue(text.contains("""android:dataExtractionRules="@xml/data_extraction_rules""""))
        assertTrue(text.contains("""android:fullBackupContent="@xml/backup_rules""""))
    }

    @Test
    fun the_rules_exclude_every_domain_from_cloud_backup_and_device_transfer() {
        val text = readRules("data_extraction_rules.xml")
        for (section in listOf("cloud-backup", "device-transfer")) {
            val body = text.substringAfter("<$section>").substringBefore("</$section>")
            assertExcludesEverything(section, body)
        }
    }

    @Test
    fun the_full_backup_rules_exclude_every_domain() {
        assertExcludesEverything("full-backup-content", readRules("backup_rules.xml"))
    }

    private fun readRules(name: String): String {
        val rules = File("src/main/res/xml/$name")
        assertTrue("rules not found at ${rules.path}", rules.isFile)
        return rules.readText()
    }

    private fun assertExcludesEverything(
        section: String,
        body: String,
    ) {
        for (domain in domains) {
            assertTrue(
                "$section does not exclude $domain",
                body.contains("""<exclude domain="$domain" path="." />"""),
            )
        }
        assertFalse("$section includes something", body.contains("<include"))
    }
}
