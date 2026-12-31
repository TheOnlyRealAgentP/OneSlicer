package desk

import android.content.Context
import android.net.Uri
import android.provider.DocumentsContract
import org.json.JSONObject
import org.orcaport.mobile.printers.KeystoreVault
import org.orcaport.mobile.ui.newest
import java.io.File
import kotlin.io.path.createTempDirectory
import org.orcaport.mobile.ui.newest
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** What nobody notices by reading one file. */
class RulesTest {
    /** Host.events is a queue: with a second reader each event reaches only one of the two, and the other one waits for ever. */
    @Test fun theEnginesEventsHaveOneReader() {
        val from = File(System.getProperty("app.sources") ?: "../app/src/main/java")
        val readers = from.walkTopDown().filter { it.extension == "kt" && it.name != "Host.kt" }.flatMap { f -> f.readLines().filter { "host.events" in it }.map { f.name } }.toList()
        assertEquals(listOf("AppState.kt"), readers)
    }
}

/** The Android classes made anew for the desktop do what the screens count on. */
class StandinsTest {
    private val dir = createTempDirectory("desk").toFile()

    @Test fun addresses() {
        val f = File(dir, "My model ä 100%+#1.stl"); val u = Uri.fromFile(f)
        assertEquals(f, Uri.parse(u.toString()).file()); assertEquals(f.name, u.lastPathSegment)
        val w = Uri.parse("https://user@Files.Example.com:8443/a%20b/c?x=1%262&y=z#part")
        assertEquals(listOf("https", "user", "Files.Example.com", "/a b/c", "part"), listOf(w.scheme, w.userInfo, w.host, w.path, w.fragment)); assertEquals(8443, w.port); assertEquals("1&2", w.getQueryParameter("x"))
        assertEquals("https://example.com/x?y=1", Uri.parse("http://example.com/x?y=1").buildUpon().scheme("https").build().toString())
        assertNull(Uri.parse("not an address").scheme); assertEquals("::1", Uri.parse("http://[::1]:80/").host)
    }

    @Test fun onlyModelsAreOffered() {
        val d = File(dir, "loads").apply { mkdirs() }
        fun zip(name: String, vararg entries: String) = java.util.zip.ZipOutputStream(File(d, name).outputStream()).use { z -> for (e in entries) { z.putNextEntry(java.util.zip.ZipEntry(e)); z.write(1); z.closeEntry() } }
        zip("parts.zip", "readme.txt", "files/Box.STL"); zip("papers.zip", "a.pdf", "b.docx"); zip("nested.zip", "more.zip")
        File(d, "half.zip").writeText("PK"); File(d, "cube.stl").writeText("solid"); File(d, "notes.txt").writeText("x"); File(d, "folder.stl").mkdirs()
        assertEquals(setOf("parts.zip", "cube.stl"), newest(d).map { it.name }.toSet())
        // one that was still arriving is looked at again when it has changed
        zip("half.zip", "a.3mf"); assertTrue("half.zip" in newest(d).map { it.name })
        assertEquals(emptyList(), newest(File(dir, "missing")))
    }

    @Test fun preferencesLast() {
        val f = File(dir, "p/window.json")
        FilePrefs(f).edit().putString("a", "ü\"").putBoolean("b", true).putInt("c", 7).putFloat("d", 1.5f).putLong("e", 1L shl 40).putStringSet("f", setOf("x", "y")).apply()
        val p = FilePrefs(f)
        assertEquals(listOf("ü\"", true, 7, 1.5f, 1L shl 40, setOf("x", "y")), listOf(p.getString("a", null), p.getBoolean("b", false), p.getInt("c", 0), p.getFloat("d", 0f), p.getLong("e", 0), p.getStringSet("f", null)))
        assertEquals(3, p.getInt("a", 3)); assertEquals("rw-------", java.nio.file.attribute.PosixFilePermissions.toString(java.nio.file.Files.getPosixFilePermissions(f.toPath())))
        p.edit().remove("a").commit(); assertFalse(FilePrefs(f).contains("a"))
        f.writeText("{half"); assertEquals(0, FilePrefs(f).getInt("c", 0)); assertEquals("{half", File(f.path + ".damaged").readText())
    }

    @Test fun aSavedFileIsWholeOrOld() {
        val c = android.content.ContentResolver(); val f = File(dir, "out.3mf").apply { writeText("old") }
        val o = c.openOutputStream(Uri.fromFile(f))!!; o.write("new".toByteArray()); assertEquals("old", f.readText()); o.close(); assertEquals("new", f.readText())
        assertContentEquals(arrayOf("out.3mf"), dir.list { _, n -> "out" in n })
        assertTrue(runCatching { c.openOutputStream(Uri.fromFile(File(dir, "no/such/folder.stl"))) }.isFailure)
        // a second file of the same name beside it, as Android does
        assertEquals("out (1).3mf", DocumentsContract.createDocument(c, Uri.fromFile(dir), "x/y", "out.3mf")!!.lastPathSegment)
        c.query(Uri.fromFile(dir), arrayOf(DocumentsContract.Document.COLUMN_DOCUMENT_ID), null, null, null)!!.use { q -> assertTrue(q.moveToNext()); assertEquals("out.3mf", q.getString(1)); assertFalse(q.moveToNext()) }
    }

    @Test fun printersKeepTheirCodesSealed() {
        System.setProperty("app.data", File(dir, "data").path)
        val ctx: Context = Desk()
        KeystoreVault(ctx).save(listOf(JSONObject().put("id", "one").put("code", "12345678").put("name", "K2")))
        val text = File(dir, "data/preferences/printers.json").readText()
        assertFalse("12345678" in text); assertTrue("K2" in text)
        val p = KeystoreVault(Desk()).load().single(); assertEquals("12345678", p.getString("code")); assertFalse(p.has("sealed"))
        // another computer's key: the rest stays, the code is asked for again
        File(dir, "data/printers.key").delete(); val q = KeystoreVault(Desk()).load().single(); assertEquals("K2", q.getString("name")); assertFalse(q.has("code"))
    }

    @Test fun colors() {
        assertEquals(0xFF112233.toInt(), android.graphics.Color.parseColor("#112233")); assertTrue(runCatching { android.graphics.Color.parseColor("#12") }.isFailure)
        val h = FloatArray(3); android.graphics.Color.colorToHSV(0xFF00FF00.toInt(), h); assertEquals(120f, h[0], 0.01f); assertEquals(0xFF00FF00.toInt(), android.graphics.Color.HSVToColor(h))
        val b = android.graphics.Bitmap.createBitmap(intArrayOf(0xFFFF0000.toInt(), 0xFF00FF00.toInt()), 2, 1, android.graphics.Bitmap.Config.ARGB_8888); assertEquals(0xFFFF0000.toInt(), b.getPixel(0, 0))
        val s = com.caverock.androidsvg.SVG.getFromString("""<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="10" height="10" style="fill:#0000FF;stroke:none"/></svg>""")
        val p = android.graphics.Bitmap.createBitmap(40, 40, android.graphics.Bitmap.Config.ARGB_8888); s.setDocumentWidth(40f); s.setDocumentHeight(40f); s.renderToCanvas(android.graphics.Canvas(p))
        assertEquals(0xFF0000FF.toInt(), p.getPixel(38, 38))
    }
}
