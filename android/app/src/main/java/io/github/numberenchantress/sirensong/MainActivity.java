package io.github.numberenchantress.sirensong;

import android.Manifest;
import android.app.ActivityManager;
import android.app.ApplicationExitInfo;
import android.app.NativeActivity;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.PackageManager;
import android.net.ConnectivityManager;
import android.net.Network;
import android.net.NetworkCapabilities;
import android.graphics.Insets;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.os.Process;
import android.system.ErrnoException;
import android.system.Os;
import android.text.InputType;
import android.util.Log;
import android.view.KeyEvent;
import android.view.SurfaceHolder;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowInsets;
import android.view.inputmethod.BaseInputConnection;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import android.view.inputmethod.InputMethodManager;
import android.window.OnBackInvokedDispatcher;
import java.io.BufferedReader;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.io.PrintWriter;
import java.io.StringWriter;
import java.nio.charset.StandardCharsets;
import java.text.DateFormat;
import java.util.Date;
import java.util.List;

/**
 * NativeActivity runs the Rust library (android.app.lib_name in the
 * manifest). This subclass fills four gaps:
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
 *   <li>Playback in the background: the library tells
 *       {@link PlaybackService} what plays ({@link #updatePlayback}), and
 *       runs the app itself while the window's surface is gone
 *       ({@link #nativeWindow}), which eframe does not.
 *   <li>The lifecycle: the process runs the library once, and gives it each
 *       activity Android makes (lifecycle.rs). While music plays, the process
 *       outlives the activity; with nothing playing it ends with it.
 * </ul>
 */
public class MainActivity extends NativeActivity {
    private static final String TAG = "sirensong";

    static {
        // The library looks for fonts for the scripts Inter lacks (Korean,
        // Japanese, Arabic) under "fonts" in each of these directories, and
        // Android keeps its own in /system/fonts.
        try {
            Os.setenv("XDG_DATA_DIRS", "/system", true);
        } catch (ErrnoException e) {
            Log.w(TAG, "no system fonts: " + e.getMessage());
        }
        // NativeActivity opens the library itself, but without registering
        // it for Java's native methods; loading it here does. It is the same
        // library, opened once.
        System.loadLibrary("sirensong_android");
    }

    /** What the keyboard did; see bridge.rs. */
    private static native void nativeIme(int kind, String text, int a, int b);

    /** The window's insets in pixels; see bridge.rs. */
    private static native void nativeInsets(int left, int top, int right, int bottom);

    /** Back, while the library takes it; see bridge.rs. */
    private static native void nativeBack();

    /** Whether Back goes to the library rather than backgrounding the app. */
    private static volatile boolean backInApp;

    /**
     * The window's surface is about to come back (true), or eframe has let
     * it go (false); see background.rs.
     */
    private static native void nativeWindow(boolean shown);

    private static final int ASK_TO_NOTIFY = 1;

    /** The activity whose window the library draws in, if there is one. */
    private static MainActivity current;

    /** Whether this process has had an activity. */
    private static boolean started;

    /** Whether the running library can be given another activity. */
    private static native boolean nativeReopens();

    private boolean resumed;

    /** Saves what the app remembers, before the process ends. */
    private static native void nativeSave();

    /**
     * The connection in use: 1 none, 2 free (Wi-Fi), 3 metered (mobile
     * data); see src/ui/phone/network.rs. Never called while the app may
     * not read the network state, which leaves it unknown.
     */
    private static native void nativeNetwork(int connection);

    /** Text shared with the app, or a link it was asked to open; see bridge.rs. */
    private static native void nativeShared(String text);

    /** This process's activity was destroyed while music played on. */
    static boolean gone;

    private KeyboardView keyboardView;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        if (started && !nativeReopens()) {
            // Not expected (lifecycle.rs): Android starts the activity in a
            // fresh process.
            endProcess(this);
        }
        boolean replaces = current != null;
        if (!started) {
            // Before super.onCreate starts the library, which shows both.
            keepJavaCrashes(this);
            recordLastExit(this);
            watchNetwork(getApplicationContext());
        }
        started = true;
        gone = false;
        current = this;
        PlaybackService.attach(this);
        // Takes the window, if another activity still has it, from eframe.
        super.onCreate(savedInstanceState);
        if (replaces) {
            nativeWindow(false);
        }
        // Back goes to the library while it has a use for it (bridge.rs);
        // otherwise it leaves the app running in the background, as Android
        // does for a root activity, instead of finishing the activity.
        getOnBackInvokedDispatcher().registerOnBackInvokedCallback(
                OnBackInvokedDispatcher.PRIORITY_DEFAULT, () -> {
                    if (backInApp) {
                        nativeBack();
                    } else {
                        moveTaskToBack(true);
                    }
                });

        // A share or link that started the app; not again when Android
        // recreates the activity with the same intent.
        if (savedInstanceState == null) {
            takeShared(getIntent());
        }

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

    /**
     * Tells the library, for as long as the process lives, whether the
     * connection in use is free or metered, so full copies wait for Wi-Fi.
     * Only where the manifest lets the app read the network state; without
     * that the library hears nothing and offers no full copies.
     */
    private static void watchNetwork(Context context) {
        if (context.checkSelfPermission(Manifest.permission.ACCESS_NETWORK_STATE)
                != PackageManager.PERMISSION_GRANTED) {
            Log.i(TAG, "the network state can't be read; full copies stay off");
            return;
        }
        // Until the first callback, which comes at once where there is a
        // connection: none known to be free.
        nativeNetwork(1);
        try {
            context.getSystemService(ConnectivityManager.class).registerDefaultNetworkCallback(
                    new ConnectivityManager.NetworkCallback() {
                        @Override
                        public void onCapabilitiesChanged(Network network,
                                NetworkCapabilities capabilities) {
                            boolean free = capabilities.hasCapability(
                                    NetworkCapabilities.NET_CAPABILITY_NOT_METERED)
                                    || capabilities.hasCapability(
                                    NetworkCapabilities.NET_CAPABILITY_TEMPORARILY_NOT_METERED);
                            nativeNetwork(free ? 2 : 3);
                        }

                        @Override
                        public void onLost(Network network) {
                            nativeNetwork(1);
                        }
                    });
        } catch (RuntimeException e) {
            Log.w(TAG, "unable to follow the network state", e);
        }
    }

    /** A share or link while the app runs (launchMode singleTask). */
    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);
        takeShared(intent);
    }

    /**
     * Hands the library the text shared with the app (the share sheet) or
     * the link it was asked to open; it opens any Spotify link in it.
     */
    private static void takeShared(Intent intent) {
        if (intent == null) {
            return;
        }
        String text = null;
        if (Intent.ACTION_SEND.equals(intent.getAction())) {
            CharSequence shared = intent.getCharSequenceExtra(Intent.EXTRA_TEXT);
            text = shared == null ? null : shared.toString();
        } else if (Intent.ACTION_VIEW.equals(intent.getAction())) {
            text = intent.getDataString();
        }
        if (text != null) {
            nativeShared(text);
        }
    }

    /** Shows the keyboard for the view holding its focus. */
    private final Runnable revealKeyboard =
            () -> getWindow().getInsetsController().show(WindowInsets.Type.ime());

    /** Called by the library: whether Back goes to it; see bridge.rs. */
    static void setBackInApp(boolean inApp) {
        backInApp = inApp;
    }

    /**
     * Called by the library: shows the keyboard for egui's focused text field,
     * starting it over (a new field, or the cursor moved), or hides it.
     */
    static void showKeyboard(boolean show, boolean password) {
        new Handler(Looper.getMainLooper()).post(() -> {
            if (current != null) {
                current.keyboard(show, password);
            }
        });
    }

    private void keyboard(boolean show, boolean password) {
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
    }

    @Override
    public void surfaceCreated(SurfaceHolder holder) {
        // Before eframe makes its window on it: the background ticks stop.
        if (this == current) {
            nativeWindow(true);
        }
        super.surfaceCreated(holder);
    }

    @Override
    public void surfaceDestroyed(SurfaceHolder holder) {
        // NativeActivity returns once eframe has dropped its window.
        super.surfaceDestroyed(holder);
        if (this == current) {
            nativeWindow(false);
        }
    }

    @Override
    protected void onResume() {
        super.onResume();
        resumed = true;
    }

    @Override
    protected void onPause() {
        resumed = false;
        super.onPause();
    }

    /**
     * Called by the library, on its own thread, whenever what this phone
     * plays changes; see media.rs and {@link PlaybackService#update}.
     */
    static void updatePlayback(boolean active, boolean playing, String title, String artist,
            String album, long durationMs, long positionMs, String artPath) {
        PlaybackService.update(active, playing, title, artist, album, durationMs, positionMs,
                artPath);
    }

    /**
     * At the first song played here: asks once whether the app may post
     * notifications, for the media notification. Media controls show on
     * the lock screen without it, and the music plays either way.
     */
    static void askToNotify() {
        if (current != null && current.resumed) {
            current.askOnce();
        }
    }

    private void askOnce() {
        if (checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS)
                == PackageManager.PERMISSION_GRANTED) {
            return;
        }
        SharedPreferences asked = getSharedPreferences("asked", MODE_PRIVATE);
        if (asked.getBoolean("notifications", false)) {
            return;
        }
        asked.edit().putBoolean("notifications", true).apply();
        requestPermissions(new String[] {Manifest.permission.POST_NOTIFICATIONS}, ASK_TO_NOTIFY);
    }

    @Override
    public void onRequestPermissionsResult(int request, String[] permissions, int[] results) {
        if (request == ASK_TO_NOTIFY) {
            boolean granted = results.length > 0
                    && results[0] == PackageManager.PERMISSION_GRANTED;
            Log.i(TAG, granted ? "notifications allowed" : "notifications refused");
        }
    }

    @Override
    protected void onDestroy() {
        if (this != current) {
            // A newer activity has taken over.
            super.onDestroy();
            return;
        }
        // Recreated for a change the manifest does not list: another
        // activity follows at once.
        boolean recreated = isChangingConfigurations() && nativeReopens();
        if (!recreated && !PlaybackService.keepsProcess()) {
            endProcess(this);
        }
        // Music plays: the process and the app go on without an activity.
        // The library's onDestroy does not wait (lifecycle.rs).
        Log.i(TAG, recreated ? "activity recreated" : "activity destroyed, the music plays on");
        gone = !recreated;
        super.onDestroy();
        current = null;
        nativeWindow(false);
    }

    /** Saves and ends the process, the service first so it is not restarted. */
    /**
     * What Android recorded about how this app's last process ended, when it
     * was a crash or the app stopped answering and it is new since the last
     * start, written for the library to show (crash_report.rs). The panic
     * itself, for a crash in the library, is in its own file.
     */
    private static void recordLastExit(Context context) {
        try {
            ActivityManager manager = context.getSystemService(ActivityManager.class);
            List<ApplicationExitInfo> exits =
                    manager.getHistoricalProcessExitReasons(null, 0, 1);
            if (exits.isEmpty()) {
                return;
            }
            ApplicationExitInfo exit = exits.get(0);
            SharedPreferences seen = context.getSharedPreferences("exits", MODE_PRIVATE);
            if (exit.getTimestamp() <= seen.getLong("seen", 0)) {
                return;
            }
            seen.edit().putLong("seen", exit.getTimestamp()).apply();
            String kind;
            switch (exit.getReason()) {
                case ApplicationExitInfo.REASON_CRASH:
                    kind = "crash (Java)";
                    break;
                case ApplicationExitInfo.REASON_CRASH_NATIVE:
                    kind = "crash (native)";
                    break;
                case ApplicationExitInfo.REASON_ANR:
                    kind = "stopped answering";
                    break;
                case ApplicationExitInfo.REASON_INITIALIZATION_FAILURE:
                    kind = "failed to start";
                    break;
                default:
                    return;
            }
            StringBuilder text = new StringBuilder("Android: ")
                    .append(kind)
                    .append(", ")
                    .append(DateFormat.getDateTimeInstance().format(new Date(exit.getTimestamp())))
                    .append(", importance ")
                    .append(exit.getImportance());
            if (exit.getDescription() != null) {
                text.append('\n').append(exit.getDescription());
            }
            // An ANR's trace is text: its first lines are the main thread's.
            if (exit.getReason() == ApplicationExitInfo.REASON_ANR) {
                try (InputStream trace = exit.getTraceInputStream()) {
                    if (trace != null) {
                        BufferedReader lines = new BufferedReader(
                                new InputStreamReader(trace, StandardCharsets.UTF_8));
                        String line;
                        int left = 60;
                        while (left-- > 0 && (line = lines.readLine()) != null) {
                            text.append('\n').append(line);
                        }
                    }
                }
            }
            write(new File(context.getFilesDir(), "last-exit.txt"), text.toString());
        } catch (IOException | RuntimeException e) {
            Log.w(TAG, "no record of the last exit: " + e);
        }
    }

    /**
     * An uncaught Java exception ends the process: its trace goes to a file
     * the next start shows, then on to Android's own handler.
     */
    private static void keepJavaCrashes(Context context) {
        File file = new File(context.getFilesDir(), "last-java-crash.txt");
        Thread.UncaughtExceptionHandler android = Thread.getDefaultUncaughtExceptionHandler();
        Thread.setDefaultUncaughtExceptionHandler((thread, error) -> {
            try {
                StringWriter trace = new StringWriter();
                error.printStackTrace(new PrintWriter(trace));
                write(file, "Java exception on thread " + thread.getName() + "\n" + trace);
            } catch (IOException | RuntimeException e) {
                Log.w(TAG, "the crash was not kept: " + e);
            }
            if (android != null) {
                android.uncaughtException(thread, error);
            }
        });
    }

    private static void write(File file, String text) throws IOException {
        try (FileOutputStream out = new FileOutputStream(file)) {
            out.write(text.getBytes(StandardCharsets.UTF_8));
        }
    }

    static void endProcess(Context context) {
        Log.i(TAG, "ending the process");
        nativeSave();
        // Nothing will play: a widget left playing would press a dead app.
        PlaybackService.showWidget(context, true);
        context.stopService(new Intent(context, PlaybackService.class));
        Process.killProcess(Process.myPid());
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
