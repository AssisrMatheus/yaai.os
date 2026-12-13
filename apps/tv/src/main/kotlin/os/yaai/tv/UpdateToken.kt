package os.yaai.tv

import android.content.ContentProvider
import android.content.ContentValues
import android.net.Uri
import android.os.Binder
import android.os.ParcelFileDescriptor

// spec: docs/repo/ci.md#tv-releases
// ADB writes through stdin. No read operation, intent extras or token in the APK.
class UpdateToken : ContentProvider() {
    override fun onCreate() = true

    override fun openFile(uri: Uri, mode: String): ParcelFileDescriptor {
        if (Binder.getCallingUid() != android.os.Process.SHELL_UID || uri.path != "/release" || mode != "w") {
            throw SecurityException()
        }
        return ParcelFileDescriptor.open(requireContext().noBackupFilesDir.resolve("release-token"),
            ParcelFileDescriptor.MODE_CREATE or ParcelFileDescriptor.MODE_TRUNCATE or ParcelFileDescriptor.MODE_WRITE_ONLY)
    }

    override fun query(uri: Uri, columns: Array<out String>?, selection: String?,
        args: Array<out String>?, order: String?) = null
    override fun getType(uri: Uri) = null
    override fun insert(uri: Uri, values: ContentValues?) = null
    override fun update(uri: Uri, values: ContentValues?, selection: String?, args: Array<out String>?) = 0
    override fun delete(uri: Uri, selection: String?, args: Array<out String>?) = 0
}
