package io.github.numberenchantress.sirensong;

import android.app.NativeActivity;
import android.graphics.Insets;
import android.os.Bundle;
import android.os.Process;
import android.util.Log;
import android.view.WindowInsets;
import android.window.OnBackInvokedDispatcher;

/**
 * NativeActivity runs the Rust library (android.app.lib_name in the
 * manifest). This subclass fills two gaps:
 *
 * <ul>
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

    /** The window's insets in pixels; see bridge.rs. */
    private static native void nativeInsets(int left, int top, int right, int bottom);

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        // Back leaves the app running in the background, as Android does
        // for a root activity, instead of finishing the activity.
        getOnBackInvokedDispatcher().registerOnBackInvokedCallback(
                OnBackInvokedDispatcher.PRIORITY_DEFAULT, () -> moveTaskToBack(true));

        getWindow().getDecorView().setOnApplyWindowInsetsListener((view, insets) -> {
            Insets covered = insets.getInsets(WindowInsets.Type.systemBars()
                    | WindowInsets.Type.displayCutout()
                    | WindowInsets.Type.ime());
            nativeInsets(covered.left, covered.top, covered.right, covered.bottom);
            return view.onApplyWindowInsets(insets);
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
}
