# X5 has no third-party dependencies and no reflection-based app classes.
# Keep the manifest-referenced activity; R8's Android rules already do this.
-keep class dev.x5.app.MainActivity { *; }
