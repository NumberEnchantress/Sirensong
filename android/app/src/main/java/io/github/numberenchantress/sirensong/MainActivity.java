package io.github.numberenchantress.sirensong;

import android.app.NativeActivity;
import android.content.Context;
import android.graphics.Insets;
import android.os.Bundle;
import android.os.Process;
import android.text.InputType;
import android.util.Log;
import android.view.KeyEvent;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowInsets;
import android.view.inputmethod.BaseInputConnection;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import android.view.inputmethod.InputMethodManager;
import android.window.OnBackInvokedDispatcher;

/**
 * NativeActivity runs the Rust library (android.app.lib_name in the
 * manifest). This subclass fills three gaps:
 *
 * <ul>
 *   <li>The soft keyboard's text. NativeActivity's own view gives the
 *       keyboard no input connection, so composed words never reach the
 *       app. A small view here offers one and passes what the keyboard does
 *       to the library ({@link #nativeIme}); the library shows and hides the
 *       keyboard for egui's text fields ({@link #showKeyboard}).
 *   <li>The window's insets: the app draws edge to edge, and the library
 *       keeps clear of the bars, the cutout and the keyboard
 *       ({@link #nativeInsets}).
 *   <li>The lifecycle: winit ignores the activity's destruction, so
 *       android_main never returns, and NativeActivity's onDestroy waits for
 *       it forever. The next launch into that process then hangs.
 * </ul>
 */
public class MainActivity extends NativeActivity {
    private static final String TAG = "sirensong";

    static {
        // NativeActivity opens the library itself, but without registering
        // it for Java's native methods; loading it here does. It is the same
        // library, opened once.
        System.loadLibrary("sirensong_android");
    }

    /** What the keyboard did; see bridge.rs. */
    private static native void nativeIme(int kind, String text, int a, int b);

    /** The window's insets in pixels; see bridge.rs. */
    private static native void nativeInsets(int left, int top, int right, int bottom);

    private KeyboardView keyboardView;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        // Back leaves the app running in the background, as Android does
        // for a root activity, instead of finishing the activity.
        getOnBackInvokedDispatcher().registerOnBackInvokedCallback(
                OnBackInvokedDispatcher.PRIORITY_DEFAULT, () -> moveTaskToBack(true));

        keyboardView = new KeyboardView(this);
        addContentView(keyboardView, new ViewGroup.LayoutParams(1, 1));

        getWindow().getDecorView().setOnApplyWindowInsetsListener((view, insets) -> {
            Insets covered = insets.getInsets(WindowInsets.Type.systemBars()
                    | WindowInsets.Type.displayCutout()
                    | WindowInsets.Type.ime());
            nativeInsets(covered.left, covered.top, covered.right, covered.bottom);
            return view.onApplyWindowInsets(insets);
        });
    }

    /** Shows the keyboard for the view holding its focus. */
    private final Runnable revealKeyboard =
            () -> getWindow().getInsetsController().show(WindowInsets.Type.ime());

    /**
     * Called by the library: shows the keyboard for egui's focused text field,
     * starting it over (a new field, or the cursor moved), or hides it.
     */
    public void showKeyboard(boolean show, boolean password) {
        runOnUiThread(() -> {
            InputMethodManager keyboard = getSystemService(InputMethodManager.class);
            keyboardView.composing = "";
            keyboardView.removeCallbacks(revealKeyboard);
            if (show) {
                keyboardView.password = password;
                if (!keyboardView.hasFocus()) {
                    keyboardView.requestFocus();
                }
                keyboard.restartInput(keyboardView);
                revealKeyboard.run();
                // A tap in a field makes egui end the word in progress,
                // which winit does by hiding the keyboard and showing it
                // again for NativeActivity's own view. The hide applies to
                // the whole window and finishes after this show; ask again
                // once it has.
                keyboardView.postDelayed(revealKeyboard, 300);
            } else {
                keyboard.hideSoftInputFromWindow(keyboardView.getWindowToken(), 0);
            }
        });
    }

    @Override
    protected void onDestroy() {
        // Destroyed anyway (configuration changes do not recreate it, see the
        // manifest): end the process so the next launch starts a fresh one.
        Log.i(TAG, "activity destroyed, ending the process");
        Process.killProcess(Process.myPid());
        super.onDestroy();
    }

    /**
     * An invisible view that holds the keyboard's focus. The app keeps the
     * text itself, so the connection only reports each edit and tells the
     * keyboard nothing of the text around the cursor.
     */
    private static final class KeyboardView extends View {
        boolean password;
        /** The word the keyboard is composing, empty when none. */
        String composing = "";

        KeyboardView(Context context) {
            super(context);
            setFocusable(true);
            setFocusableInTouchMode(true);
        }

        @Override
        public boolean onCheckIsTextEditor() {
            return true;
        }

        @Override
        public InputConnection onCreateInputConnection(EditorInfo info) {
            info.inputType = password
                    ? InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_PASSWORD
                    : InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_AUTO_CORRECT;
            // NO_PERSONALIZED_LEARNING: the keyboard shouldn't learn
            // from what is typed here, such as searches.
            info.imeOptions = EditorInfo.IME_ACTION_DONE
                    | EditorInfo.IME_FLAG_NO_FULLSCREEN
                    | EditorInfo.IME_FLAG_NO_EXTRACT_UI
                    | EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING;
            info.initialSelStart = 0;
            info.initialSelEnd = 0;
            return new Connection(this);
        }

        private final class Connection extends BaseInputConnection {
            Connection(View view) {
                super(view, false);
            }

            @Override
            public boolean commitText(CharSequence text, int newCursorPosition) {
                composing = "";
                nativeIme(0, text.toString(), 0, 0);
                return true;
            }

            @Override
            public boolean setComposingText(CharSequence text, int newCursorPosition) {
                composing = text.toString();
                nativeIme(1, composing, 0, 0);
                return true;
            }

            @Override
            public boolean finishComposingText() {
                if (!composing.isEmpty()) {
                    nativeIme(0, composing, 0, 0);
                    composing = "";
                }
                return true;
            }

            /** Composing an earlier word again needs its text, which only the app has. */
            @Override
            public boolean setComposingRegion(int start, int end) {
                return false;
            }

            @Override
            public boolean deleteSurroundingText(int before, int after) {
                nativeIme(2, null, before, after);
                return true;
            }

            @Override
            public boolean sendKeyEvent(KeyEvent event) {
                if (event.getAction() == KeyEvent.ACTION_DOWN) {
                    nativeIme(3, null, event.getKeyCode(), event.getUnicodeChar());
                } else if (event.getAction() == KeyEvent.ACTION_UP) {
                    nativeIme(3, null, event.getKeyCode(), -1);
                }
                return true;
            }

            /** The keyboard's Done key is Enter. */
            @Override
            public boolean performEditorAction(int action) {
                nativeIme(3, null, KeyEvent.KEYCODE_ENTER, 0);
                nativeIme(3, null, KeyEvent.KEYCODE_ENTER, -1);
                return true;
            }
        }
    }
}
