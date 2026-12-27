package dev.x5.app

import android.Manifest
import android.app.Activity
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.provider.Settings
import java.io.File

/**
 * Direct access to real Android shared device storage (/storage/emulated/0,
 * including Download/) using standard Android permissions only (no root, no
 * ADB, no Shizuku). Falls back cleanly to X5 app storage when ungranted.
 */
object StorageAccess {
    const val REQ_STORAGE_PERMISSION = 4201

    fun sharedStorageRoot(): File = Environment.getExternalStorageDirectory()

    fun downloadsDir(): File =
        Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS)

    fun documentsDir(): File =
        Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOCUMENTS)

    fun hasAllFilesAccess(context: Context): Boolean {
        return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            Environment.isExternalStorageManager()
        } else {
            context.checkSelfPermission(Manifest.permission.WRITE_EXTERNAL_STORAGE) ==
                PackageManager.PERMISSION_GRANTED
        }
    }

    fun requestAllFilesAccess(activity: Activity) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            try {
                val intent = Intent(
                    Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION,
                    Uri.parse("package:${activity.packageName}")
                )
                activity.startActivity(intent)
            } catch (_: Exception) {
                try {
                    activity.startActivity(Intent(Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION))
                } catch (_: Exception) {
                }
            }
        } else {
            activity.requestPermissions(
                arrayOf(
                    Manifest.permission.READ_EXTERNAL_STORAGE,
                    Manifest.permission.WRITE_EXTERNAL_STORAGE
                ),
                REQ_STORAGE_PERMISSION
            )
        }
    }

    /** True if [path] is inside X5 app storage or (when granted) shared device storage. */
    fun isAllowedFilePath(context: Context, path: File): Boolean {
        return try {
            val target = path.canonicalFile
            val appBase = context.filesDir.canonicalFile
            if (target.path == appBase.path || target.path.startsWith(appBase.path + File.separator)) {
                return true
            }
            if (hasAllFilesAccess(context)) {
                val shared = sharedStorageRoot().canonicalFile
                if (target.path == shared.path || target.path.startsWith(shared.path + File.separator)) {
                    return true
                }
            }
            false
        } catch (_: Exception) {
            false
        }
    }

    /** Preferred browse root: real device storage when granted, else X5 app filesDir. */
    fun defaultBrowseRoot(context: Context): File {
        val shared = sharedStorageRoot()
        return if (hasAllFilesAccess(context) && shared.isDirectory && shared.canRead()) {
            shared
        } else {
            context.filesDir
        }
    }

    /** Preferred download directory when directly writable via POSIX paths. */
    fun writableDownloadsDir(context: Context): File {
        val pub = downloadsDir()
        if (hasAllFilesAccess(context)) {
            if (!pub.exists()) pub.mkdirs()
            if (pub.isDirectory && pub.canWrite()) return pub
        }
        val appDl = File(context.filesDir, "Downloads")
        if (!appDl.exists()) appDl.mkdirs()
        return appDl
    }
}
