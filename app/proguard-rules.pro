# Shrink release R8 rules (шаг 48). Секреты подписи не хранятся в репозитории.
# UniFFI/JNA: Kotlin-биндинги и интерфейсы JNA загружаются рефлексией/нативно.
-keep class dev.randoteam.shrink.core.** { *; }
-keep class com.sun.jna.** { *; }
-keep interface com.sun.jna.** { *; }
-keepclassmembers class * extends com.sun.jna.Library { *; }
-keepclasseswithmembernames class * { native <methods>; }
-dontwarn java.awt.**
-dontwarn javax.swing.**
-dontwarn com.sun.jna.**

# Room/KSP сгенерированные DAO/Database.
-keep class dev.randoteam.shrink.data.db.** { *; }
-keep class * extends androidx.room.RoomDatabase { *; }
-keep @androidx.room.Entity class * { *; }
-keepclassmembers class * { @androidx.room.* <fields>; }

# Kotlin/Compose/Media3 metadata, нужные для работы и сериализации.
-keepattributes *Annotation*, Signature, InnerClasses, EnclosingMethod, RuntimeVisibleAnnotations, RuntimeVisibleParameterAnnotations
-keep class kotlin.Metadata { *; }
-dontwarn org.jetbrains.annotations.**
# Тестовые библиотеки не входят в release (Robolectric/Roborazzi/KSP только compile/test).
-dontwarn org.robolectric.**
