package io.github.promethyxx.oxywall

import android.app.Activity
import android.app.NativeActivity
import android.app.WallpaperManager
import android.content.ComponentName
import android.content.Intent
import android.net.Uri
import java.io.File

private const val PICK_FOLDER = 1
private const val PICK_IMAGE = 2

/** The Android calls that need an activity. Rust drives them and polls for the answers. */
class MainActivity : NativeActivity() {
    @Volatile private var folder: String? = null
    @Volatile private var result: String? = null

    fun pickFolder() {
        runOnUiThread { startActivityForResult(Intent(Intent.ACTION_OPEN_DOCUMENT_TREE), PICK_FOLDER) }
    }

    fun pickWallpaper() {
        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT)
            .addCategory(Intent.CATEGORY_OPENABLE)
            .setType("image/*")
        runOnUiThread { startActivityForResult(intent, PICK_IMAGE) }
    }

    fun applyWallpaper(path: String) {
        Thread { setWallpaper(Uri.fromFile(File(path))) }.start()
    }

    fun openLiveWallpaper(): String {
        return try {
            startActivity(
                Intent(WallpaperManager.ACTION_CHANGE_LIVE_WALLPAPER).putExtra(
                    WallpaperManager.EXTRA_LIVE_WALLPAPER_COMPONENT,
                    ComponentName(this, RotationWallpaper::class.java),
                )
            )
            ""
        } catch (e: Exception) {
            e.toString()
        }
    }

    fun screenSize(): String {
        val bounds = windowManager.maximumWindowMetrics.bounds
        return "${bounds.width()}x${bounds.height()}"
    }

    /** The folder chosen since the last call, or an empty string. */
    fun takeFolder(): String = folder.orEmpty().also { folder = null }

    /** "ok", an error message, or an empty string while there is nothing to report. */
    fun takeResult(): String = result.orEmpty().also { result = null }

    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        val uri = data?.data
        if (resultCode != Activity.RESULT_OK || uri == null) return
        when (requestCode) {
            PICK_FOLDER -> keepFolder(uri)
            PICK_IMAGE -> Thread { setWallpaper(uri) }.start()
        }
    }

    private fun keepFolder(uri: Uri) {
        try {
            contentResolver.takePersistableUriPermission(uri, Intent.FLAG_GRANT_READ_URI_PERMISSION)
            folder = uri.toString()
        } catch (e: SecurityException) {
            result = e.toString()
        }
    }

    private fun setWallpaper(uri: Uri) {
        result = try {
            contentResolver.openInputStream(uri).use { stream ->
                checkNotNull(stream) { "cannot open $uri" }
                WallpaperManager.getInstance(this).setStream(stream)
            }
            "ok"
        } catch (e: Exception) {
            e.toString()
        }
    }
}
