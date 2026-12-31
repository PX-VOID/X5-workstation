package dev.x5.app

import android.content.Context
import android.util.Log
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.security.MessageDigest

/**
 * Runtime theme + terminal settings loaded from the editable layer.
 * Defaults mirror the built-in Phase 6 palette; invalid values are ignored
 * and reported by [EditableLayer] so a bad edit never kills the UI.
 */
object Theme {
    private val DEFAULT_ANSI = intArrayOf(
        0xFF000000.toInt(), 0xFFCD0000.toInt(), 0xFF00CD00.toInt(), 0xFFCDCD00.toInt(),
        0xFF0000EE.toInt(), 0xFFCD00CD.toInt(), 0xFF00CDCD.toInt(), 0xFFE5E5E5.toInt(),
        0xFF7F7F7F.toInt(), 0xFFFF0000.toInt(), 0xFF00FF00.toInt(), 0xFFFFFF00.toInt(),
        0xFF5C5CFF.toInt(), 0xFFFF00FF.toInt(), 0xFF00FFFF.toInt(), 0xFFFFFFFF.toInt()
    )

    @Volatile var bg = 0xFF0B0F14.toInt()
    @Volatile var fg = 0xFFE6EDF3.toInt()
    @Volatile var cursor = 0xFF58A6FF.toInt()
    @Volatile var selection = 0xFF264F78.toInt()
    @Volatile var topBar = 0xFF161B22.toInt()
    @Volatile var panel = 0xFF161B22.toInt()
    @Volatile var panelAlt = 0xFF0F141A.toInt()
    @Volatile var raised = 0xFF1F2630.toInt()
    @Volatile var border = 0xFF30363D.toInt()
    @Volatile var muted = 0xFF8B949E.toInt()
    @Volatile var accent = 0xFF58A6FF.toInt()
    @Volatile var warn = 0xFFFFD580.toInt()
    @Volatile var terminalFontSize = 15f
    @Volatile var scrollback = 1000
    @Volatile var ansi = DEFAULT_ANSI.copyOf()

    private fun resetDefaults() {
        bg = 0xFF0B0F14.toInt()
        fg = 0xFFE6EDF3.toInt()
        cursor = 0xFF58A6FF.toInt()
        selection = 0xFF264F78.toInt()
        topBar = 0xFF161B22.toInt()
        panel = 0xFF161B22.toInt()
        panelAlt = 0xFF0F141A.toInt()
        raised = 0xFF1F2630.toInt()
        border = 0xFF30363D.toInt()
        muted = 0xFF8B949E.toInt()
        accent = 0xFF58A6FF.toInt()
        warn = 0xFFFFD580.toInt()
        terminalFontSize = 15f
        scrollback = 1000
        ansi = DEFAULT_ANSI.copyOf()
    }

    private fun parseHex(raw: String): Int? {
        val s = raw.trim()
        if (!s.matches(Regex("#[0-9A-Fa-f]{6}"))) return null
        return try {
            0xFF000000.toInt() or s.substring(1).toInt(16)
        } catch (_: Exception) {
            null
        }
    }

    private fun readColor(obj: JSONObject, key: String, errors: MutableList<String>, apply: (Int) -> Unit) {
        if (!obj.has(key)) return
        val raw = obj.optString(key, "")
        val c = parseHex(raw)
        if (c == null) errors.add("theme.json: $key must be #RRGGBB") else apply(c)
    }

    /** Load theme.json + terminal.json from the layer. Never throws. */
    fun load(layerDir: File): List<String> {
        val errors = ArrayList<String>()
        resetDefaults()
        val themeFile = File(layerDir, "theme.json")
        if (themeFile.isFile) {
            try {
                val o = JSONObject(themeFile.readText())
                readColor(o, "bg", errors) { bg = it }
                readColor(o, "fg", errors) { fg = it }
                readColor(o, "cursor", errors) { cursor = it }
                readColor(o, "selection", errors) { selection = it }
                readColor(o, "top_bar", errors) { topBar = it }
                readColor(o, "panel", errors) { panel = it }
                readColor(o, "panel_alt", errors) { panelAlt = it }
                readColor(o, "raised", errors) { raised = it }
                readColor(o, "border", errors) { border = it }
                readColor(o, "muted", errors) { muted = it }
                readColor(o, "accent", errors) { accent = it }
                readColor(o, "warn", errors) { warn = it }
            } catch (e: Exception) {
                errors.add("theme.json: ${e.message ?: "invalid JSON"}")
            }
        }
        val termFile = File(layerDir, "terminal.json")
        if (termFile.isFile) {
            try {
                val o = JSONObject(termFile.readText())
                if (o.has("font_size")) {
                    val v = o.optDouble("font_size", 15.0)
                    if (v.isNaN() || v < 8.0 || v > 32.0) {
                        errors.add("terminal.json: font_size must be 8..32")
                    } else {
                        terminalFontSize = v.toFloat()
                    }
                }
                if (o.has("scrollback")) {
                    val v = o.optInt("scrollback", 1000)
                    if (v < 100 || v > 10000) {
                        errors.add("terminal.json: scrollback must be 100..10000")
                    } else {
                        scrollback = v
                    }
                }
                val arr = o.optJSONArray("palette")
                if (arr != null) {
                    if (arr.length() != 16) {
                        errors.add("terminal.json: palette must have 16 colors")
                    } else {
                        val next = DEFAULT_ANSI.copyOf()
                        var ok = true
                        for (i in 0 until 16) {
                            val c = parseHex(arr.optString(i, ""))
                            if (c == null) {
                                errors.add("terminal.json: palette[$i] must be #RRGGBB")
                                ok = false
                            } else {
                                next[i] = c
                            }
                        }
                        if (ok) ansi = next
                    }
                }
            } catch (e: Exception) {
                errors.add("terminal.json: ${e.message ?: "invalid JSON"}")
            }
        }
        return errors
    }
}

/** Browser and file-manager settings loaded from the editable layer. */
object LayerConfig {
    @Volatile var browserSearch = "https://duckduckgo.com/?q={q}"
    @Volatile var browserHome = ""
    @Volatile var browserUserAgent = ""
    @Volatile var filesShowHidden = false
    @Volatile var filesStartPath = ""

    fun load(layerDir: File, errors: MutableList<String>) {
        browserSearch = "https://duckduckgo.com/?q={q}"
        browserHome = ""
        browserUserAgent = ""
        filesShowHidden = false
        filesStartPath = ""

        val browserFile = File(layerDir, "browser.json")
        if (browserFile.isFile) {
            try {
                val o = JSONObject(browserFile.readText())
                val search = o.optString("search", browserSearch).trim()
                if (!search.contains("{q}")) {
                    errors.add("browser.json: search must contain {q}")
                } else {
                    browserSearch = search
                }
                browserHome = o.optString("home", "").trim()
                browserUserAgent = o.optString("user_agent", "").trim()
            } catch (e: Exception) {
                errors.add("browser.json: ${e.message ?: "invalid JSON"}")
            }
        }
        val filesFile = File(layerDir, "files.json")
        if (filesFile.isFile) {
            try {
                val o = JSONObject(filesFile.readText())
                filesShowHidden = o.optBoolean("show_hidden", false)
                filesStartPath = o.optString("start_path", "").trim()
            } catch (e: Exception) {
                errors.add("files.json: ${e.message ?: "invalid JSON"}")
            }
        }
    }
}

/**
 * The unchangeable APK base and the editable layer on top of it.
 *
 * Base = compiled app (dex/resources/native libs) installed read-only by
 * Android. Editable layer = files under `linux-home/.x5/layer` (guest
 * `/root/.x5/layer`): theme, terminal, browser, files config, layout,
 * shell rc and custom tool scripts. All layer edits are confined to that
 * directory; the base manifest is stored outside it and verified.
 */
object EditableLayer {
    private const val TAG = "X5"
    private const val SCHEMA = 1
    private const val README_NAME = "README.md"

    @Volatile var revision = 0
    @Volatile var lastErrors: List<String> = emptyList()

    fun dir(ctx: Context): File = File(LinuxRuntime.homeDir(ctx), ".x5/layer")
    fun shellRc(ctx: Context): File = File(dir(ctx), "shell/rc.sh")
    fun binDir(ctx: Context): File = File(dir(ctx), "bin")
    fun layoutsDir(ctx: Context): File = File(dir(ctx), "layouts")
    fun liveLayout(ctx: Context): File = File(dir(ctx), "layout.json")
    private fun baseLockFile(ctx: Context): File = File(ctx.filesDir, "x5-base.lock.json")

    private fun seedIfMissing(file: File, content: String, executable: Boolean = false) {
        try {
            if (file.isFile && file.length() > 0) return
            file.parentFile?.mkdirs()
            file.writeText(content)
            if (executable) file.setExecutable(true, false)
        } catch (e: Exception) {
            Log.w(TAG, "layer seed failed ${file.name}: ${e.message}")
        }
    }

    /** Create the editable layer defaults and the base lock manifest. */
    fun ensure(ctx: Context) {
        val app = ctx.applicationContext
        val layer = dir(app)
        for (d in listOf(
            layer, File(layer, "shell"), binDir(app), layoutsDir(app)
        )) d.mkdirs()

        seedIfMissing(File(layer, README_NAME), DEFAULT_README)
        seedIfMissing(File(layer, "theme.json"), DEFAULT_THEME)
        seedIfMissing(File(layer, "terminal.json"), DEFAULT_TERMINAL)
        seedIfMissing(File(layer, "browser.json"), DEFAULT_BROWSER)
        seedIfMissing(File(layer, "files.json"), DEFAULT_FILES)
        seedIfMissing(File(layer, "layout.json"), PRESET_SINGLE)
        seedIfMissing(File(layer, "shell/rc.sh"), DEFAULT_RC)
        seedIfMissing(File(layer, "shell/guest-rc.sh"), DEFAULT_GUEST_RC)
        seedIfMissing(File(layer, "bin/x5-example"), DEFAULT_EXAMPLE_BIN, executable = true)
        seedIfMissing(File(layer, "layouts/single.json"), PRESET_SINGLE)
        seedIfMissing(File(layer, "layouts/dev.json"), PRESET_DEV)
        ensureBaseLock(app)
    }

    /** Load all configs and bump the revision; returns errors for display. */
    fun reload(ctx: Context): List<String> {
        val app = ctx.applicationContext
        val errors = ArrayList<String>()
        errors.addAll(Theme.load(dir(app)))
        LayerConfig.load(dir(app), errors)
        lastErrors = errors
        revision++
        // Touch a marker so the shell can show the revision without IPC.
        try {
            File(dir(app), ".revision").writeText("$revision\n")
        } catch (_: Exception) {
        }
        return errors
    }

    private val REQUIRED_LAYER_FILES = listOf(
        "README.md", "theme.json", "terminal.json", "browser.json",
        "files.json", "layout.json", "shell/rc.sh", "shell/guest-rc.sh",
        "layouts/single.json", "layouts/dev.json"
    )

    /** Validate boot health: base lock, required layer files, config errors. */
    fun healthErrors(ctx: Context, configErrors: List<String>): List<String> {
        val app = ctx.applicationContext
        val out = ArrayList<String>()
        if (!verifyBase(app).startsWith("base: locked and verified")) {
            out.add("base lock failed")
        }
        val d = dir(app)
        for (rel in REQUIRED_LAYER_FILES) {
            val f = File(d, rel)
            if (!f.isFile) out.add("missing $rel")
        }
        out.addAll(configErrors)
        try {
            val o = JSONObject(File(d, "layout.json").readText())
            val arr = o.optJSONArray("workspaces")
            if (arr == null || arr.length() == 0) {
                out.add("layout.json: need workspaces[]")
            } else {
                fun checkNode(o: JSONObject): String? {
                    if (o.optString("type", "pane") == "split") {
                        val a = o.optJSONObject("first") ?: return "split missing first"
                        val b = o.optJSONObject("second") ?: return "split missing second"
                        checkNode(a)?.let { return it }
                        checkNode(b)?.let { return it }
                    }
                    return null
                }
                for (i in 0 until arr.length()) {
                    val w = arr.optJSONObject(i)
                    val root = w?.optJSONObject("root")
                    if (w == null || root == null) {
                        out.add("layout.json: workspace $i missing root")
                        break
                    }
                    val bad = checkNode(root)
                    if (bad != null) {
                        out.add("layout.json: $bad")
                        break
                    }
                }
            }
        } catch (e: Exception) {
            out.add("layout.json: ${e.message ?: "invalid JSON"}")
        }
        return out
    }

    /** Last-resort repair when no good snapshot exists: rewrite config defaults. */
    fun repairConfigDefaults(ctx: Context) {
        val app = ctx.applicationContext
        val layer = dir(app)
        for (d in listOf(layer, File(layer, "shell"), binDir(app), layoutsDir(app))) d.mkdirs()
        for ((name, content, exe) in listOf(
            Triple(README_NAME, DEFAULT_README, false),
            Triple("theme.json", DEFAULT_THEME, false),
            Triple("terminal.json", DEFAULT_TERMINAL, false),
            Triple("browser.json", DEFAULT_BROWSER, false),
            Triple("files.json", DEFAULT_FILES, false),
            Triple("layout.json", PRESET_SINGLE, false),
            Triple("shell/rc.sh", DEFAULT_RC, false),
            Triple("shell/guest-rc.sh", DEFAULT_GUEST_RC, false),
            Triple("layouts/single.json", PRESET_SINGLE, false),
            Triple("layouts/dev.json", PRESET_DEV, false),
            Triple("bin/x5-example", DEFAULT_EXAMPLE_BIN, true)
        )) {
            val f = File(layer, name)
            f.parentFile?.mkdirs()
            f.writeText(content)
            if (exe) f.setExecutable(true, false)
        }
    }

    /** Resolve a path inside the editable layer; null if it escapes the layer. */
    fun resolveEditable(ctx: Context, rel: String): File? {
        return try {
            val base = dir(ctx).canonicalFile
            val target = File(base, rel).canonicalFile
            if (target == base || target.path.startsWith(base.path + File.separator)) {
                target
            } else {
                null
            }
        } catch (_: Exception) {
            null
        }
    }

    /** Human list of editable parts and their paths. */
    fun editableParts(ctx: Context): String {
        val d = dir(ctx)
        return "theme=${File(d, "theme.json").absolutePath}; " +
            "terminal=${File(d, "terminal.json").absolutePath}; " +
            "layout=${liveLayout(ctx).absolutePath}; " +
            "layouts=${layoutsDir(ctx).absolutePath}; " +
            "browser=${File(d, "browser.json").absolutePath}; " +
            "files=${File(d, "files.json").absolutePath}; " +
            "shell=${shellRc(ctx).absolutePath}; " +
            "tools=${binDir(ctx).absolutePath}"
    }

    fun statusLine(ctx: Context): String {
        val errs = lastErrors
        val errText = if (errs.isEmpty()) "config=ok" else "errors=${errs.size}"
        return "layer r${revision} $errText dir=${dir(ctx).absolutePath}"
    }

    // ------------------------- immutable base lock -------------------------

    private fun sha256(file: File): String {
        val md = MessageDigest.getInstance("SHA-256")
        file.inputStream().use { input ->
            val buf = ByteArray(32 * 1024)
            while (true) {
                val n = input.read(buf)
                if (n <= 0) break
                md.update(buf, 0, n)
            }
        }
        return md.digest().joinToString("") { "%02x".format(it) }
    }

    private fun baseFiles(ctx: Context): List<File> {
        val out = ArrayList<File>()
        val info = ctx.applicationInfo
        val apk = File(info.sourceDir)
        if (apk.isFile) out.add(apk)
        val libDir = File(info.nativeLibraryDir)
        libDir.listFiles()
            ?.filter { it.isFile && it.name.endsWith(".so") }
            ?.sortedBy { it.name }
            ?.forEach { out.add(it) }
        return out
    }

    private fun baseManifest(ctx: Context, files: List<File>): JSONObject {
        val o = JSONObject()
        o.put("schema", SCHEMA)
        o.put("locked", true)
        o.put("package", ctx.packageName)
        try {
            val pi = ctx.packageManager.getPackageInfo(ctx.packageName, 0)
            o.put("version_name", pi.versionName ?: "")
            @Suppress("DEPRECATION")
            o.put("version_code", pi.versionCode)
        } catch (_: Exception) {
        }
        o.put("editable_layer", dir(ctx).absolutePath)
        val arr = JSONArray()
        for (f in files) {
            val e = JSONObject()
            e.put("name", f.name)
            e.put("path", f.absolutePath)
            e.put("size", f.length())
            e.put("sha256", sha256(f))
            arr.put(e)
        }
        o.put("files", arr)
        return o
    }

    private fun ensureBaseLock(ctx: Context) {
        try {
            val f = baseLockFile(ctx)
            var currentVersion = ""
            try {
                val pi = ctx.packageManager.getPackageInfo(ctx.packageName, 0)
                currentVersion = (pi.versionName ?: "") + ":" +
                    (if (android.os.Build.VERSION.SDK_INT >= 28) pi.longVersionCode else {
                        @Suppress("DEPRECATION")
                        pi.versionCode.toLong()
                    })
            } catch (_: Exception) {
            }
            if (f.isFile) {
                try {
                    val old = JSONObject(f.readText())
                    val oldVer = old.optString("version_name", "") + ":" +
                        old.optLong("version_code", 0)
                    if (oldVer == currentVersion && old.optInt("schema", 0) == SCHEMA) return
                } catch (_: Exception) {
                }
            }
            // The previous manifest is written read-only; re-enable owner
            // write before replacing it on an app upgrade.
            f.setWritable(true, true)
            f.writeText(baseManifest(ctx, baseFiles(ctx)).toString(2) + "\n")
            f.setReadable(true, false)
            f.setWritable(false, false)
        } catch (e: Exception) {
            Log.w(TAG, "base lock failed: ${e.message}")
        }
    }

    /** Verify the APK base is unchanged vs the recorded manifest. */
    fun verifyBase(ctx: Context): String {
        val f = baseLockFile(ctx)
        if (!f.isFile) return "base: no lock manifest"
        return try {
            val manifest = JSONObject(f.readText())
            val files = baseFiles(ctx)
            val byPath = files.associateBy { it.absolutePath }
            val arr = manifest.optJSONArray("files") ?: JSONArray()
            var changed = 0
            var missing = 0
            for (i in 0 until arr.length()) {
                val e = arr.optJSONObject(i) ?: continue
                val path = e.optString("path", "")
                val want = e.optString("sha256", "")
                val file = byPath[path] ?: File(path).takeIf { it.isFile }
                if (file == null) {
                    missing++
                } else if (sha256(file) != want) {
                    changed++
                }
            }
            val extra = files.size - arr.length()
            if (changed == 0 && missing == 0 && extra == 0) {
                "base: locked and verified (${arr.length()} immutable entries)"
            } else {
                "base: MISMATCH changed=$changed missing=$missing extra=$extra"
            }
        } catch (e: Exception) {
            "base: verify failed: ${e.message}"
        }
    }

    fun baseInfo(ctx: Context): String {
        return "base=read-only APK (boot, process start, snapshot, health check, ${baseFiles(ctx).size} entries); " +
            "lock=${baseLockFile(ctx).absolutePath}; " +
            verifyBase(ctx)
    }

    // ------------------------- default layer content -------------------------

    private val DEFAULT_README = """
# X5 editable layer

Everything in this directory is part of X5's editable layer and can be
changed while X5 is running. The APK itself (compiled app, resources,
native libraries) is the immutable base; this layer cannot modify it.

Files:
- theme.json       UI + terminal colors (#RRGGBB)
- terminal.json    font_size (8..32), scrollback (100..10000), 16-color palette
- layout.json      live tiling layout; edit + reload to change panes
- layouts/         layout presets (copy layout.json or use `x5 layout save NAME`)
- browser.json     search template with {q}, home URL, user_agent
- files.json       show_hidden (true/false), start_path
- shell/rc.sh      sourced by x5sh: env vars, aliases (`alias name='...'`)
- shell/guest-rc.sh optional ENV file for interactive Alpine /bin/sh
- bin/             executable scripts on PATH; override tools or add commands

Reload after editing:
    x5 layer reload        # reload theme/config/layout + shell rc
    layer reload           # same, from the shell
    x5 layer status | base | verify | edit theme.json | list

Edit with nano/vim in a terminal pane, or from another pane/shell.
Invalid JSON or colors are reported by `x5 layer reload`; the old/default
value is kept so a bad edit never stops X5. A layout edit applies to the
open workspace tree; new panes are created for the new layout.
""".trimStart() + "\n"

    private val DEFAULT_THEME = """
{
  "bg": "#0B0F14",
  "fg": "#E6EDF3",
  "cursor": "#58A6FF",
  "selection": "#264F78",
  "top_bar": "#161B22",
  "panel": "#161B22",
  "panel_alt": "#0F141A",
  "raised": "#1F2630",
  "border": "#30363D",
  "muted": "#8B949E",
  "accent": "#58A6FF",
  "warn": "#FFD580"
}
""".trimStart()

    private val DEFAULT_TERMINAL = """
{
  "font_size": 15,
  "scrollback": 1000,
  "palette": [
    "#000000", "#CD0000", "#00CD00", "#CDCD00",
    "#0000EE", "#CD00CD", "#00CDCD", "#E5E5E5",
    "#7F7F7F", "#FF0000", "#00FF00", "#FFFF00",
    "#5C5CFF", "#FF00FF", "#00FFFF", "#FFFFFF"
  ]
}
""".trimStart()

    private val DEFAULT_BROWSER = """
{
  "search": "https://duckduckgo.com/?q={q}",
  "home": "",
  "user_agent": ""
}
""".trimStart()

    private val DEFAULT_FILES = """
{
  "show_hidden": false,
  "start_path": ""
}
""".trimStart()

    private val DEFAULT_RC = """
# X5 editable shell rc. Sourced by x5sh at start and after `x5 layer reload`.
# Environment variables and aliases defined here are available in every pane.

export X5_EDITABLE_LAYER=1

# Example aliases (edit freely):
alias ll='ls -l'
alias layer-rc='cat "${'$'}X5_LAYER_DIR/shell/rc.sh"'

# Example custom shell command (also see bin/ for scripts on PATH):
alias hello-layer='echo hello from X5 editable layer'
""".trimStart()

    private val DEFAULT_GUEST_RC = """
# X5 editable Alpine guest rc. Sourced by interactive Alpine /bin/sh
# through ENV=/root/.x5/layer/shell/guest-rc.sh.
export X5_EDITABLE_LAYER=1
alias ll='ls -l'
alias hello-layer='echo hello from X5 editable layer (Alpine)'
""".trimStart()

    private val DEFAULT_EXAMPLE_BIN = """
#!/bin/sh
# Example editable-layer tool. Files in this bin/ directory are on PATH
# in X5 shell and in the Alpine guest (/root/.x5/layer/bin).
echo "x5 editable layer tool: ${'$'}0"
""".trimStart()

    private val PRESET_SINGLE = """
{
  "version": 1,
  "active": 0,
  "workspaces": [
    {
      "focus": 0,
      "root": { "type": "pane", "kind": "terminal" }
    }
  ]
}
""".trimStart()

    private val PRESET_DEV = """
{
  "version": 1,
  "active": 0,
  "workspaces": [
    {
      "focus": 0,
      "root": {
        "type": "split",
        "orientation": "h",
        "ratio": 0.55,
        "first": { "type": "pane", "kind": "terminal" },
        "second": {
          "type": "split",
          "orientation": "v",
          "ratio": 0.5,
          "first": { "type": "pane", "kind": "browser" },
          "second": { "type": "pane", "kind": "files" }
        }
      }
    }
  ]
}
""".trimStart()
}
