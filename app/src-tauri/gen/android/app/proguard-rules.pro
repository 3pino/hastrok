# Preserve class names and line numbers in crash stack traces.
-keepattributes SourceFile,LineNumberTable
-dontobfuscate

# WorkManager, which ML Kit brings in, makes its database by reflection: without this the app stops as it starts
-keep class * extends androidx.room.RoomDatabase { <init>(); }