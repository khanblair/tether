package app.tether.core

import android.content.Context

private const val CORE_LIBRARY_NAME = "tether_core"

/** Loads the native core library before a native call. */
fun interface NativeLoader {
    /** Loads the native library. */
    fun load()
}

/** Loads Tether's Rust library through the system class loader. */
object SystemNativeLoader : NativeLoader {
    override fun load() {
        System.loadLibrary(CORE_LIBRARY_NAME)
    }
}

internal fun interface NativeInitCall<T> {
    operator fun invoke(context: T): Boolean
}

/** Initializes the Android TLS verifier used by git HTTPS transport. */
object TlsInit {
    /** The JNI entry point that initializes rustls-platform-verifier. */
    @JvmStatic
    external fun nativeInit(context: Context): Boolean

    /** Loads the core and initializes the verifier with the app context. */
    fun init(
        context: Context,
        loader: NativeLoader = SystemNativeLoader,
        onFailure: (Throwable?) -> Unit = {},
    ): Boolean =
        init(
            loader = loader,
            context = context.applicationContext,
            nativeCall = NativeInitCall(::nativeInit),
            onFailure = onFailure,
        )

    internal fun <T> init(
        loader: NativeLoader,
        context: T,
        nativeCall: NativeInitCall<T>,
        onFailure: (Throwable?) -> Unit = {},
    ): Boolean =
        try {
            loader.load()
            nativeCall(context).also { success ->
                if (!success) onFailure(null)
            }
        } catch (error: LinkageError) {
            onFailure(error)
            false
        } catch (error: IllegalStateException) {
            onFailure(error)
            false
        } catch (error: SecurityException) {
            onFailure(error)
            false
        }
}
