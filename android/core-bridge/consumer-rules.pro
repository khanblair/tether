# JNA and the UniFFI generated bindings are loaded by reflection and by native code.
-keep class com.sun.jna.** { *; }
-keepclassmembers class * extends com.sun.jna.** { public *; }
-keep class app.tether.core.generated.** { *; }
-dontwarn java.awt.*
# The Rust TLS verifier calls this Kotlin component by name through JNI, so shrinking must keep it.
-keep, includedescriptorclasses class org.rustls.platformverifier.** { *; }
# TlsInit's native method is looked up by its mangled name.
-keep class app.tether.core.TlsInit { native <methods>; }
