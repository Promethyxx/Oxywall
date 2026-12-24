package io.github.promethyxx.oxywall

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Color
import android.graphics.Rect
import android.net.Uri
import android.os.Handler
import android.os.HandlerThread
import android.provider.DocumentsContract
import android.service.wallpaper.WallpaperService
import android.util.Log
import android.view.SurfaceHolder
import org.json.JSONObject
import java.io.File
import java.io.InputStream
import java.time.Instant
import java.time.ZoneId
import kotlin.math.abs
import kotlin.math.ln
import kotlin.math.max
import kotlin.math.min

private const val TAG = "Oxywall"
private const val MAX_DEPTH = 4
private const val MAX_TRIES = 30

/** A live wallpaper showing the pictures of a folder, as set up in `live.json` by the app. */
class RotationWallpaper : WallpaperService() {
    override fun onCreateEngine(): Engine = RotationEngine()

    private inner class RotationEngine : Engine() {
        private val thread = HandlerThread("rotation").apply { start() }
        private val handler = Handler(thread.looper)
        private val prefs = getSharedPreferences("rotation", Context.MODE_PRIVATE)
        private val tick = Runnable { draw() }
        private var width = 0
        private var height = 0
        @Volatile private var shown = false

        override fun onSurfaceChanged(holder: SurfaceHolder, format: Int, w: Int, h: Int) {
            handler.post {
                width = w
                height = h
                draw()
            }
        }

        override fun onVisibilityChanged(visible: Boolean) {
            shown = visible
            handler.removeCallbacks(tick)
            if (visible) handler.post(tick)
        }

        override fun onDestroy() {
            shown = false
            thread.quitSafely()
            super.onDestroy()
        }

        private fun draw() {
            handler.removeCallbacks(tick)
            if (width == 0 || height == 0) return
            var interval = 600_000L
            var at: Long? = null
            try {
                val settings = JSONObject(File(filesDir, "oxywall_config/live.json").readText())
                interval = max(settings.getLong("seconds"), 60L) * 1000
                // Minutes after midnight, only set for an interval in days.
                at = if (settings.isNull("at")) null else settings.getLong("at")
                val now = System.currentTimeMillis()
                var current = prefs.getString("current", null)
                if (current == null || now >= due(prefs.getLong("changed", 0), interval, at)) {
                    current = next(settings.getString("folder"))
                    if (current != null) {
                        prefs.edit().putString("current", current).putLong("changed", now).apply()
                    }
                }
                val bitmap = current?.let { load(it) }
                if (bitmap == null) prefs.edit().remove("current").apply()
                paint(bitmap)
            } catch (e: Exception) {
                Log.w(TAG, "rotation failed", e)
                paint(null)
            }
            if (shown) {
                val wait = due(prefs.getLong("changed", 0), interval, at) - System.currentTimeMillis()
                handler.postDelayed(tick, wait.coerceIn(1000, interval))
            }
        }

        /** When the picture changed at `changed` has to be replaced. */
        private fun due(changed: Long, interval: Long, at: Long?): Long {
            if (at == null) return changed + interval
            val zone = ZoneId.systemDefault()
            val day = Instant.ofEpochMilli(changed).atZone(zone).toLocalDateTime().minusMinutes(at).toLocalDate()
            return day.plusDays(interval / 86_400_000).atStartOfDay().plusMinutes(at)
                .atZone(zone).toInstant().toEpochMilli()
        }

        /** A picture not shown yet, preferably shaped like the screen. */
        private fun next(folder: String): String? {
            val pictures = if (folder.startsWith("content://")) {
                documents(Uri.parse(folder))
            } else {
                File(folder).walk().maxDepth(MAX_DEPTH + 1)
                    .filter { it.isFile && it.extension.lowercase() in listOf("jpg", "jpeg", "png") }
                    .map { it.absolutePath }
                    .toList()
            }
            if (pictures.isEmpty()) return null
            var seen = prefs.getStringSet("seen", emptySet()).orEmpty()
            var left = pictures.filter { it !in seen }
            if (left.isEmpty()) {
                seen = emptySet()
                left = pictures
            }
            val screen = width.toDouble() / height
            val tries = left.shuffled().take(MAX_TRIES)
            val chosen = tries.minByOrNull { picture ->
                val size = bounds(picture)
                if (size.outWidth <= 0 || size.outHeight <= 0) Double.MAX_VALUE
                else abs(ln(size.outWidth.toDouble() / size.outHeight / screen))
            }
            if (chosen != null) prefs.edit().putStringSet("seen", seen + chosen).apply()
            return chosen
        }

        private fun documents(tree: Uri): List<String> {
            val found = mutableListOf<String>()
            fun visit(id: String, depth: Int) {
                val children = DocumentsContract.buildChildDocumentsUriUsingTree(tree, id)
                val columns = arrayOf(
                    DocumentsContract.Document.COLUMN_DOCUMENT_ID,
                    DocumentsContract.Document.COLUMN_MIME_TYPE,
                )
                contentResolver.query(children, columns, null, null, null)?.use { cursor ->
                    while (cursor.moveToNext()) {
                        val child = cursor.getString(0)
                        val mime = cursor.getString(1)
                        if (mime == DocumentsContract.Document.MIME_TYPE_DIR) {
                            if (depth < MAX_DEPTH) visit(child, depth + 1)
                        } else if (mime == "image/jpeg" || mime == "image/png") {
                            found.add(DocumentsContract.buildDocumentUriUsingTree(tree, child).toString())
                        }
                    }
                }
            }
            visit(DocumentsContract.getTreeDocumentId(tree), 0)
            return found
        }

        private fun open(picture: String): InputStream? =
            if (picture.startsWith("content://")) contentResolver.openInputStream(Uri.parse(picture))
            else File(picture).inputStream()

        private fun bounds(picture: String): BitmapFactory.Options {
            val options = BitmapFactory.Options().apply { inJustDecodeBounds = true }
            try {
                open(picture)?.use { BitmapFactory.decodeStream(it, null, options) }
            } catch (e: Exception) {
                Log.w(TAG, "cannot read $picture", e)
            }
            return options
        }

        /** Decodes at the lowest power-of-two size that still covers the screen. */
        private fun load(picture: String): Bitmap? {
            val size = bounds(picture)
            var sample = 1
            while (size.outWidth / (sample * 2) >= width && size.outHeight / (sample * 2) >= height) {
                sample *= 2
            }
            val options = BitmapFactory.Options().apply { inSampleSize = sample }
            return try {
                open(picture)?.use { BitmapFactory.decodeStream(it, null, options) }
            } catch (e: Exception) {
                Log.w(TAG, "cannot decode $picture", e)
                null
            }
        }

        private fun paint(bitmap: Bitmap?) {
            val canvas = surfaceHolder.lockCanvas() ?: return
            try {
                canvas.drawColor(Color.BLACK)
                if (bitmap != null) {
                    val scale = max(width.toFloat() / bitmap.width, height.toFloat() / bitmap.height)
                    val w = min(bitmap.width, (width / scale).toInt())
                    val h = min(bitmap.height, (height / scale).toInt())
                    val x = (bitmap.width - w) / 2
                    val y = (bitmap.height - h) / 2
                    canvas.drawBitmap(bitmap, Rect(x, y, x + w, y + h), Rect(0, 0, width, height), null)
                }
            } finally {
                surfaceHolder.unlockCanvasAndPost(canvas)
            }
        }
    }
}
