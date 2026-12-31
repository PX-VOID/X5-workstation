package dev.x5.app

import android.app.Activity
import android.app.Dialog
import android.content.Context
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.text.InputType
import android.util.TypedValue
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.view.WindowManager
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import java.io.File

/**
 * First-run interactive setup + quick guide.
 *
 * Choices are written to the editable layer (theme.json, layout.json and
 * shell/rc.sh) and applied with the normal `layer reload` path, so everything
 * chosen here remains editable later.
 */
object Onboarding {
    private const val PREFS = "x5_state"
    private const val KEY_DONE = "setup_done_v1"
    private const val ALIAS_MARKER = "# X5 setup aliases"

    private data class ThemePreset(
        val name: String,
        val bg: String, val fg: String, val cursor: String, val selection: String,
        val topBar: String, val panel: String, val panelAlt: String, val raised: String,
        val border: String, val muted: String, val accent: String, val warn: String
    )

    private val THEMES = listOf(
        ThemePreset("Midnight", "#0B0F14", "#E6EDF3", "#58A6FF", "#264F78",
            "#161B22", "#161B22", "#0F141A", "#1F2630", "#30363D", "#8B949E", "#58A6FF", "#FFD580"),
        ThemePreset("Amber", "#14110B", "#F4E9D8", "#FFB454", "#5A3A12",
            "#1C1710", "#1C1710", "#100D08", "#2A2218", "#3D3122", "#A8977B", "#FFB454", "#FFD580"),
        ThemePreset("Forest", "#0A120E", "#E3F1E7", "#5FD38D", "#1F4D33",
            "#102018", "#102018", "#0B1611", "#193325", "#294737", "#86A393", "#5FD38D", "#FFD580"),
        ThemePreset("Slate", "#0C0C0D", "#F2F2F2", "#D0D0D0", "#3A3A3A",
            "#18181A", "#18181A", "#111113", "#242428", "#34343A", "#9A9AA3", "#E8E8E8", "#FFD580")
    )

    private val LAYOUTS = listOf(
        "Single" to """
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
""".trimStart(),
        "Dev split" to """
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
""".trimStart(),
        "Two terms" to """
{
  "version": 1,
  "active": 0,
  "workspaces": [
    {
      "focus": 0,
      "root": {
        "type": "split",
        "orientation": "h",
        "ratio": 0.5,
        "first": { "type": "pane", "kind": "terminal" },
        "second": { "type": "pane", "kind": "terminal" }
      }
    }
  ]
}
""".trimStart()
    )

    private fun dp(ctx: Context, v: Int): Int =
        (v * ctx.resources.displayMetrics.density + 0.5f).toInt()

    private fun rounded(bg: Int, strokeColor: Int? = null, radius: Int = 12): GradientDrawable {
        val g = GradientDrawable()
        g.setColor(bg)
        g.cornerRadius = radius.toFloat()
        if (strokeColor != null) g.setStroke(1, strokeColor)
        return g
    }

    private fun themeJson(t: ThemePreset): String = """
{
  "bg": "${t.bg}",
  "fg": "${t.fg}",
  "cursor": "${t.cursor}",
  "selection": "${t.selection}",
  "top_bar": "${t.topBar}",
  "panel": "${t.panel}",
  "panel_alt": "${t.panelAlt}",
  "raised": "${t.raised}",
  "border": "${t.border}",
  "muted": "${t.muted}",
  "accent": "${t.accent}",
  "warn": "${t.warn}"
}
""".trimStart()

    fun isDone(activity: Activity): Boolean =
        activity.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getBoolean(KEY_DONE, false)

    fun reset(activity: Activity) {
        activity.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit()
            .remove(KEY_DONE).apply()
    }

    private fun markDone(activity: Activity) {
        activity.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit()
            .putBoolean(KEY_DONE, true).apply()
    }

    // ------------------------- setup wizard -------------------------

    fun showSetup(activity: Activity) {
        val ctx = activity
        val card = LinearLayout(ctx).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(ctx, 18), dp(ctx, 16), dp(ctx, 18), dp(ctx, 16))
            background = rounded(Theme.panel, Theme.border, 16)
        }

        // Header
        val head = LinearLayout(ctx).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
        }
        head.addView(ImageView(ctx).apply {
            setImageResource(R.drawable.x5_logo)
            layoutParams = LinearLayout.LayoutParams(dp(ctx, 42), dp(ctx, 42))
        })
        val titles = LinearLayout(ctx).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(ctx, 10), 0, 0, 0)
        }
        titles.addView(TextView(ctx).apply {
            text = "Welcome to X5"
            setTextColor(Theme.fg)
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 20f)
            setTypeface(typeface, Typeface.BOLD)
        })
        titles.addView(TextView(ctx).apply {
            text = "A tiny Linux-style workspace. Pick a start — change it anytime."
            setTextColor(Theme.muted)
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 12f)
        })
        head.addView(titles)
        card.addView(head)

        // Theme chooser
        card.addView(sectionLabel(ctx, "1 · Theme"))
        val swatch = TextView(ctx).apply {
            text = "  terminal preview  x5  "
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 13f)
            setPadding(dp(ctx, 10), dp(ctx, 8), dp(ctx, 10), dp(ctx, 8))
            setTypeface(Typeface.MONOSPACE)
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT
            ).apply { topMargin = dp(ctx, 4); bottomMargin = dp(ctx, 8) }
        }
        card.addView(swatch)
        var themeIdx = 0
        val themeRow = LinearLayout(ctx).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
        }
        val themeChips = ArrayList<TextView>()
        for ((i, t) in THEMES.withIndex()) {
            val chip = TextView(ctx).apply {
                text = t.name
                gravity = Gravity.CENTER
                setTextSize(TypedValue.COMPLEX_UNIT_SP, 12f)
                setPadding(dp(ctx, 8), dp(ctx, 7), dp(ctx, 8), dp(ctx, 7))
                layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
                    .apply { marginEnd = if (i < THEMES.size - 1) dp(ctx, 6) else 0 }
                setOnClickListener {
                    themeIdx = i
                    for ((j, c) in themeChips.withIndex()) {
                        val sel = j == themeIdx
                        val accent = Color.parseColor(THEMES[j].accent)
                        c.setTextColor(if (sel) Color.parseColor(THEMES[j].bg) else Theme.fg)
                        c.background = rounded(
                            if (sel) accent else Theme.raised,
                            if (sel) accent else Theme.border, 9
                        )
                    }
                    swatch.setBackgroundColor(Color.parseColor(t.bg))
                    swatch.setTextColor(Color.parseColor(t.fg))
                }
            }
            themeChips.add(chip)
            themeRow.addView(chip)
        }
        card.addView(themeRow)
        // initialize theme selection
        themeChips[0].post { themeChips[0].performClick() }

        // Layout chooser
        card.addView(sectionLabel(ctx, "2 · Layout"))
        var layoutIdx = 0
        val layoutRow = LinearLayout(ctx).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
        }
        val layoutChips = ArrayList<TextView>()
        for ((i, pair) in LAYOUTS.withIndex()) {
            val chip = TextView(ctx).apply {
                text = pair.first
                gravity = Gravity.CENTER
                setTextSize(TypedValue.COMPLEX_UNIT_SP, 12f)
                setPadding(dp(ctx, 6), dp(ctx, 7), dp(ctx, 6), dp(ctx, 7))
                layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
                    .apply { marginEnd = if (i < LAYOUTS.size - 1) dp(ctx, 6) else 0 }
                setOnClickListener {
                    layoutIdx = i
                    for ((j, c) in layoutChips.withIndex()) {
                        val sel = j == layoutIdx
                        c.setTextColor(if (sel) Theme.bg else Theme.fg)
                        c.background = rounded(
                            if (sel) Theme.accent else Theme.raised,
                            if (sel) Theme.accent else Theme.border, 9
                        )
                    }
                }
            }
            layoutChips.add(chip)
            layoutRow.addView(chip)
        }
        card.addView(layoutRow)
        layoutChips[0].post { layoutChips[0].performClick() }

        // Options row
        card.addView(sectionLabel(ctx, "3 · Extras"))
        var addAliases = true
        val extras = LinearLayout(ctx).apply {
            orientation = LinearLayout.VERTICAL
        }
        fun extraToggle(label: String, initial: Boolean, onToggle: (Boolean) -> Unit): TextView {
            var on = initial
            lateinit var tv: TextView
            fun render() {
                tv.text = (if (on) "✓ " else "○ ") + label
                tv.setTextColor(if (on) Theme.fg else Theme.muted)
                tv.background = rounded(if (on) Theme.raised else Theme.panelAlt, Theme.border, 9)
            }
            tv = TextView(ctx).apply {
                setTextSize(TypedValue.COMPLEX_UNIT_SP, 12f)
                setPadding(dp(ctx, 10), dp(ctx, 8), dp(ctx, 10), dp(ctx, 8))
                setOnClickListener {
                    on = !on
                    onToggle(on)
                    render()
                }
            }
            render()
            extras.addView(tv, LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT
            ).apply { bottomMargin = dp(ctx, 6) })
            return tv
        }
        extraToggle("Add helpful aliases (ll, gs, py, snap)", true) { addAliases = it }
        card.addView(extras)

        // Tips
        val tips = TextView(ctx).apply {
            text = "Quick tips\n" +
                "•  `:` opens the command launcher\n" +
                "•  `LY` reloads your edits; `SN` saves a snapshot\n" +
                "•  `?` or `x5 guide` opens the help card"
            setTextColor(Theme.muted)
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 11.5f)
            setLineSpacing(0f, 1.15f)
            setPadding(dp(ctx, 2), dp(ctx, 4), dp(ctx, 2), dp(ctx, 6))
        }
        card.addView(tips)

        // Buttons
        val buttons = LinearLayout(ctx).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.END
            setPadding(0, dp(ctx, 6), 0, 0)
        }
        lateinit var dialogRef: Dialog
        val guideBtn = TextView(ctx).apply {
            text = "Guide"
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 13f)
            setTextColor(Theme.fg)
            setPadding(dp(ctx, 12), dp(ctx, 8), dp(ctx, 12), dp(ctx, 8))
            background = rounded(Theme.raised, Theme.border, 10)
            setOnClickListener {
                dialogRef.dismiss()
                showGuide(activity)
            }
        }
        buttons.addView(guideBtn)

        val startBtn = TextView(ctx).apply {
            text = "Start using X5"
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 13f)
            setTypeface(typeface, Typeface.BOLD)
            setTextColor(Theme.bg)
            setPadding(dp(ctx, 16), dp(ctx, 8), dp(ctx, 16), dp(ctx, 8))
            background = rounded(Theme.accent, Theme.accent, 10)
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT
            ).apply { marginStart = dp(ctx, 8) }
            setOnClickListener {
                val theme = THEMES[themeIdx]
                val layoutName = LAYOUTS[layoutIdx].first
                val layoutRaw = LAYOUTS[layoutIdx].second
                val err = applySetup(activity, theme, layoutName, layoutRaw, addAliases)
                dialogRef.dismiss()
                if (err == null) {
                    val summary = "theme=${theme.name} layout=$layoutName " +
                        "aliases=${if (addAliases) "on" else "off"}"
                    val ok = (activity as? MainActivity)?.onboardingApplied(summary) ?: run {
                        activity.recreate()
                        true
                    }
                    if (ok) markDone(activity)
                } else {
                    markDone(activity)
                    (activity as? MainActivity)?.showOnboardingError(err)
                }
            }
        }
        buttons.addView(startBtn)
        card.addView(buttons)

        val scroll = ScrollView(ctx).apply {
            isFillViewport = false
            setBackgroundColor(Color.TRANSPARENT)
            addView(card, FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT
            ))
        }
        val dialog = Dialog(ctx)
        dialog.requestWindowFeature(android.view.Window.FEATURE_NO_TITLE)
        dialog.setContentView(scroll)
        dialog.setCanceledOnTouchOutside(false)
        dialogRef = dialog
        dialog.window?.setBackgroundDrawable(android.graphics.drawable.ColorDrawable(Color.TRANSPARENT))
        val width = (ctx.resources.displayMetrics.widthPixels * 0.92f).toInt().coerceAtMost(dp(ctx, 520))
        val height = (ctx.resources.displayMetrics.heightPixels * 0.9f).toInt()
        dialog.window?.setLayout(width, WindowManager.LayoutParams.WRAP_CONTENT)
        dialog.show()
        // Clamp tall content so it scrolls on small screens.
        dialog.window?.decorView?.post {
            val cur = scroll.height
            if (cur > height) {
                scroll.layoutParams = FrameLayout.LayoutParams(
                    ViewGroup.LayoutParams.MATCH_PARENT, height
                )
                scroll.requestLayout()
            }
            dialog.window?.setLayout(width, WindowManager.LayoutParams.WRAP_CONTENT)
        }
    }

    private fun sectionLabel(ctx: Context, text: String): TextView =
        TextView(ctx).apply {
            this.text = text
            setTextColor(Theme.accent)
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 11f)
            setTypeface(typeface, Typeface.BOLD)
            setPadding(0, dp(ctx, 12), 0, dp(ctx, 8))
        }

    private fun applySetup(
        activity: Activity,
        theme: ThemePreset,
        layoutName: String,
        layoutRaw: String,
        addAliases: Boolean
    ): String? {
        return try {
            val ctx = activity.applicationContext
            EditableLayer.ensure(ctx)
            val dir = EditableLayer.dir(ctx)
            File(dir, "theme.json").writeText(themeJson(theme))
            File(dir, "layout.json").writeText(layoutRaw)
            // Keep named preset copy in sync for the chosen layout.
            val presetName = when (layoutName) {
                "Dev split" -> "dev"
                "Two terms" -> "two-terms"
                else -> "single"
            }
            val presetFile = File(EditableLayer.layoutsDir(ctx), "$presetName.json")
            presetFile.parentFile?.mkdirs()
            presetFile.writeText(layoutRaw)
            if (addAliases) {
                val rc = EditableLayer.shellRc(ctx)
                rc.parentFile?.mkdirs()
                val cur = if (rc.isFile) rc.readText() else ""
                if (!cur.contains(ALIAS_MARKER)) {
                    val block = "\n$ALIAS_MARKER\n" +
                        "alias ll='ls -l'\n" +
                        "alias gs='git status'\n" +
                        "alias py='python3'\n" +
                        "alias snap='x5 snapshot take'\n"
                    rc.writeText(cur + block)
                }
            }
            null
        } catch (e: Exception) {
            e.message ?: "could not save setup"
        }
    }

    // ------------------------- quick guide -------------------------

    fun showGuide(activity: Activity) {
        val ctx = activity
        val card = LinearLayout(ctx).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(ctx, 18), dp(ctx, 16), dp(ctx, 18), dp(ctx, 16))
            background = rounded(Theme.panel, Theme.border, 16)
        }
        card.addView(TextView(ctx).apply {
            text = "X5 guide"
            setTextColor(Theme.fg)
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 20f)
            setTypeface(typeface, Typeface.BOLD)
        })
        card.addView(TextView(ctx).apply {
            text = "Small, quick reference. Full docs: px-void.github.io/X5-workstation"
            setTextColor(Theme.muted)
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 11.5f)
            setPadding(0, dp(ctx, 2), 0, dp(ctx, 8))
        })

        fun addSection(title: String, body: String) {
            card.addView(TextView(ctx).apply {
                text = title
                setTextColor(Theme.accent)
                setTextSize(TypedValue.COMPLEX_UNIT_SP, 12f)
                setTypeface(typeface, Typeface.BOLD)
                setPadding(0, dp(ctx, 10), 0, dp(ctx, 3))
            })
            card.addView(TextView(ctx).apply {
                text = body
                setTextColor(Theme.fg)
                setTextSize(TypedValue.COMPLEX_UNIT_SP, 12.5f)
                setLineSpacing(0f, 1.15f)
            })
        }
        addSection("Start", "Open the launcher with `:` (or the `:` button).\n" +
            "Try: term · browser URL · files [path] · split right browser · ws new\n" +
            "Top bar: +  T+  B+  F+  ×  BK  AG  LY  SN  ?  :\n" +
            "LY reloads layer edits. SN takes a snapshot. ? opens this card.")
        addSection("Customize (live, no restart)", "All edits live in ~/.x5/layer:\n" +
            "x5 layer edit theme.json\n" +
            "x5 layer edit terminal.json\n" +
            "x5 layer edit shell/rc.sh\n" +
            "x5 layer reload      (or tap LY)\n" +
            "x5 layout save NAME · x5 layout load NAME · x5 layout list\n" +
            "x5 layer verify      (check the locked APK base)")
        addSection("Snapshots + self-heal", "X5 snapshots the editable layer before changes and keeps the last 5.\n" +
            "x5 snapshot take my-label\n" +
            "x5 snapshot list · x5 snapshot status\n" +
            "x5 snapshot restore latest · x5 snapshot restore ID\n" +
            "x5 snapshot keep 5\n" +
            "If boot or reload sees a broken config/layout, X5 restores the last good snapshot automatically.")
        addSection("Backup + sync", "Back up selected folders with the delta store:\n" +
            "x5 backup add ~/notes · x5 backup snapshot\n" +
            "x5 backup remote set URL [branch]\n" +
            "x5 backup sync        (git push + pull)\n" +
            "x5 backup list · x5 backup status")
        addSection("Linux tools", "Run git, nano, python3, apk, curl and more directly in a terminal.\n" +
            "First Linux tool command extracts the small Alpine runtime.\n" +
            "x5 layer edit bin/ adds your own tools to PATH.")
        addSection("On-device source", "x5 source status checks optional tools.\n" +
            "x5 source fetch gets the X5 repo; edit in a terminal, build/install when a toolchain is available.\n" +
            "See docs/on-device-source.md or the docs site for limits.")
        addSection("Docs", "Guide site: https://px-void.github.io/X5-workstation/\n" +
            "Repo + releases: https://github.com/PX-VOID/X5-workstation")

        val close = TextView(ctx).apply {
            text = "Close"
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 13f)
            setTypeface(typeface, Typeface.BOLD)
            setTextColor(Theme.bg)
            setPadding(dp(ctx, 16), dp(ctx, 8), dp(ctx, 16), dp(ctx, 8))
            background = rounded(Theme.accent, Theme.accent, 10)
            gravity = Gravity.CENTER
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT
            ).apply { topMargin = dp(ctx, 14) }
        }
        card.addView(close)
        val scroll = ScrollView(ctx).apply {
            setBackgroundColor(Color.TRANSPARENT)
            addView(card, FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT
            ))
        }
        val dialog = Dialog(ctx)
        dialog.requestWindowFeature(android.view.Window.FEATURE_NO_TITLE)
        dialog.setContentView(scroll)
        close.setOnClickListener { dialog.dismiss() }
        dialog.window?.setBackgroundDrawable(android.graphics.drawable.ColorDrawable(Color.TRANSPARENT))
        val width = (ctx.resources.displayMetrics.widthPixels * 0.92f).toInt().coerceAtMost(dp(ctx, 520))
        val maxH = (ctx.resources.displayMetrics.heightPixels * 0.86f).toInt()
        dialog.window?.setLayout(width, maxH)
        dialog.show()
    }
}
