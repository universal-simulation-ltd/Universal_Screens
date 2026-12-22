package com.universalsim.extender

import android.content.Context
import android.text.InputType
import android.view.KeyEvent
import android.view.View
import android.view.inputmethod.BaseInputConnection
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputConnection
import android.view.inputmethod.InputMethodManager

/**
 * The phone's own keyboard for Remote control (James, 2026-12-19: "can we use
 * the phone's OSK to write in input fields"). A hidden view that takes the
 * keyboard's input and sends it to the computer: letters, emoji and other
 * languages as typed text (`Input::Text`, which every host types), Delete as
 * Backspace and Enter as Enter, so it lands in whatever field has focus there.
 *
 * Asks for no suggestions (a visible-password field, which Gboard and Samsung
 * type into key by key). A keyboard that composes anyway is followed: each
 * change to the word being composed is sent as Backspaces and the new letters.
 * Matches the iPhone's `RemoteKeyboard`.
 */
class KeyCatcherView(context: Context) : View(context) {
    var session: ExtenderSession? = null
    var modifiers = RemoteModifiers()

    init {
        isFocusable = true
        isFocusableInTouchMode = true
    }

    override fun onCheckIsTextEditor() = true

    override fun onCreateInputConnection(outAttrs: EditorInfo): InputConnection {
        outAttrs.inputType = InputType.TYPE_CLASS_TEXT or
            InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD or
            InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
        outAttrs.imeOptions = EditorInfo.IME_FLAG_NO_EXTRACT_UI or
            EditorInfo.IME_FLAG_NO_FULLSCREEN or EditorInfo.IME_ACTION_NONE
        return Connection()
    }

    fun show() {
        requestFocus()
        imm().showSoftInput(this, InputMethodManager.SHOW_IMPLICIT)
    }

    fun hide() {
        imm().hideSoftInputFromWindow(windowToken, 0)
        clearFocus()
    }

    private fun imm() = context.getSystemService(Context.INPUT_METHOD_SERVICE) as InputMethodManager

    private fun backspace(n: Int = 1) = repeat(n) { modifiers.tap(session, HID_BACKSPACE) }

    private fun type(text: String) {
        // Line by line, so a pasted or multi-line commit presses Enter between lines.
        text.split('\n').forEachIndexed { i, part ->
            if (i > 0) modifiers.tap(session, HID_ENTER)
            if (part.isNotEmpty()) {
                modifiers.clear() // nothing it could be a shortcut with
                session?.sendText(part)
            }
        }
    }

    private inner class Connection : BaseInputConnection(this@KeyCatcherView, false) {
        /** What the keyboard is composing now, already typed on the computer. */
        private var composing = ""

        /**
         * A letter after a tapped modifier is a shortcut, not part of a word: it
         * is sent as a key and the keyboard starts afresh, or its next change to
         * the word would type the letter as well.
         */
        private fun shortcut(next: String): Boolean {
            val added = if (next.startsWith(composing)) next.substring(composing.length) else return false
            if (added.length != 1 || !modifiers.shortcut(session, added[0])) return false
            composing = ""
            post { imm().restartInput(this@KeyCatcherView) }
            return true
        }

        private fun moveTo(next: String) {
            val keep = composing.commonPrefixWith(next).length
            backspace(composing.length - keep)
            type(next.substring(keep))
            composing = next
        }

        override fun setComposingText(text: CharSequence, newCursorPosition: Int): Boolean {
            if (shortcut(text.toString())) return true
            moveTo(text.toString())
            return true
        }

        override fun commitText(text: CharSequence, newCursorPosition: Int): Boolean {
            if (shortcut(text.toString())) return true
            moveTo(text.toString())
            composing = ""
            return true
        }

        override fun finishComposingText(): Boolean {
            composing = ""
            return true
        }

        override fun deleteSurroundingText(beforeLength: Int, afterLength: Int): Boolean {
            if (composing.isNotEmpty()) {
                val n = minOf(beforeLength, composing.length)
                composing = composing.dropLast(n)
                backspace(n)
                backspace(beforeLength - n)
            } else {
                backspace(maxOf(beforeLength, 1))
            }
            return true
        }

        override fun sendKeyEvent(event: KeyEvent): Boolean {
            if (event.action != KeyEvent.ACTION_DOWN) return true
            when (event.keyCode) {
                KeyEvent.KEYCODE_DEL -> backspace()
                KeyEvent.KEYCODE_ENTER, KeyEvent.KEYCODE_NUMPAD_ENTER -> modifiers.tap(session, HID_ENTER)
                KeyEvent.KEYCODE_TAB -> modifiers.tap(session, HID_TAB)
                else -> {
                    val c = event.unicodeChar
                    if (c != 0 && !(c < 0x80 && modifiers.shortcut(session, c.toChar()))) {
                        type(String(Character.toChars(c)))
                    }
                }
            }
            return true
        }

        override fun performEditorAction(editorAction: Int): Boolean {
            modifiers.tap(session, HID_ENTER)
            return true
        }
    }

    private companion object {
        const val HID_ENTER = 0x28
        const val HID_BACKSPACE = 0x2A
        const val HID_TAB = 0x2B
    }
}
