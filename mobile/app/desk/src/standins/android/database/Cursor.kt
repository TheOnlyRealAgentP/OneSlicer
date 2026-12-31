package android.database

/** The rows of a small table of texts. */
class Cursor(private val rows: List<List<String?>>) : AutoCloseable {
    private var at = -1
    fun moveToFirst(): Boolean { at = 0; return rows.isNotEmpty() }
    fun moveToNext(): Boolean { at++; return at < rows.size }
    fun getString(i: Int): String = rows[at].getOrNull(i).orEmpty()
    override fun close() {}
}
