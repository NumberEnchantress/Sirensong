package io.github.numberenchantress.sirensong;

import android.app.NativeActivity;
import android.os.Bundle;
import android.os.Process;
import android.util.Log;
import android.window.OnBackInvokedDispatcher;

/**
 * NativeActivity runs the Rust library (android.app.lib_name in the
 * manifest). This subclass only works around one gap: winit ignores the
 * activity's destruction, so android_main never returns, and NativeActivity's
 * onDestroy waits for it forever. The next launch into that process then
 * hangs.
 */
public class MainActivity extends NativeActivity {
    private static final String TAG = "sirensong";

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        // Back leaves the app running in the background, as Android does
        // for a root activity, instead of finishing the activity.
        getOnBackInvokedDispatcher().registerOnBackInvokedCallback(
                OnBackInvokedDispatcher.PRIORITY_DEFAULT, () -> moveTaskToBack(true));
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
