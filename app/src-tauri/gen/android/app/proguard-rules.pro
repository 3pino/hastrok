# Preserve class names and line numbers in crash stack traces.
-keepattributes SourceFile,LineNumberTable
-dontobfuscate

# ML Kit and the WorkManager it brings in make some of their classes by reflection, which R8 does not see
# Without this the app stops as it starts
-keep class * extends androidx.room.RoomDatabase { <init>(); }
# Without this handwriting is not read
-keep class * implements com.google.firebase.components.ComponentRegistrar { <init>(); }