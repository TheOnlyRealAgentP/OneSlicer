package android.system

object Os { fun symlink(from: String, to: String) { java.nio.file.Files.createSymbolicLink(java.nio.file.Path.of(to), java.nio.file.Path.of(from)) } }
