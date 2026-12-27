package io.github.numberenchantress.sirensong;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.appwidget.AppWidgetManager;
import android.content.ComponentName;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.pm.ServiceInfo;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.drawable.Icon;
import android.media.AudioAttributes;
import android.media.AudioFocusRequest;
import android.media.AudioManager;
import android.media.MediaMetadata;
import android.media.session.MediaSession;
import android.media.session.PlaybackState;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.os.SystemClock;
import android.util.Log;
import android.view.View;
import android.widget.RemoteViews;

import java.util.Objects;

/**
 * Keeps the music playing with the app in the background or the screen off,
 * and shows it in a media notification and on the lock screen.
 *
 * <p>The Rust library plays the music (librespot, through AAudio) and tells
 * {@link #update} what this phone plays whenever that changes. While a song
 * plays here this service runs in the foreground (type mediaPlayback), so
 * Android keeps the process and its audio going; a MediaSession carries the
 * song's title, artist and cover to the notification, the lock screen and
 * the system's media controls, and takes their buttons and a headset's
 * back to the library ({@link #nativeCommand}). The service also asks for
 * audio focus while playing and pauses when headphones are unplugged.
 *
 * <p>After ten minutes paused, or once playback moves to another device or
 * stops, the service ends and the notification goes with it. The service
 * runs only in a process the activity started: nothing restarts it.
 */
public class PlaybackService extends Service {
    private static final String TAG = "sirensong";
    private static final String CHANNEL = "playback";
    private static final int NOTIFICATION = 1;
    /** How long a pause keeps the notification and the foreground service. */
    private static final long PAUSED_FOR = 10 * 60 * 1000;
    /** The cover's longest side for the notification and the lock screen. */
    private static final int ART_SIZE = 720;
    private static final int WIDGET_ART_SIZE = 192;

    private static final String ACTION_PLAY = "play";
    private static final String ACTION_PAUSE = "pause";
    private static final String ACTION_NEXT = "next";
    private static final String ACTION_PREVIOUS = "previous";
    private static final String ACTION_DISMISS = "dismiss";

    /** A button pressed: see media.rs for the codes. */
    static native void nativeCommand(int code, long argument);

    private static final int PLAY = 1;
    private static final int PAUSE = 2;
    private static final int NEXT = 4;
    private static final int PREVIOUS = 5;
    private static final int SEEK = 6;

    /** What this phone plays, as the library last told it. */
    private static final class Song {
        boolean active;
        boolean playing;
        String title = "";
        String artist = "";
        String album = "";
        long durationMs;
        long positionMs;
        long at;
        String artPath;
        Bitmap art;
        /** The cover small enough for the widget, which goes through a binder call. */
        Bitmap smallArt;
    }

    private static final Handler main = new Handler(Looper.getMainLooper());
    private static Song song = new Song();
    private static MediaSession session;
    private static PlaybackService running;
    private static boolean starting;
    private static Context app;
    private static AudioFocusRequest focus;
    private static boolean focusHeld;
    /** A call or another app's sound has the focus for a while; it comes back after. */
    private static boolean focusLent;
    /** Paused for a call or another app's sound: play again once it ends. */
    private static boolean resumeOnFocus;
    private static boolean noisyListening;

    /**
     * Called by the library on its own thread: what this phone plays. The
     * cover is decoded here, off Android's UI thread, when it changes.
     */
    static void update(boolean active, boolean playing, String title, String artist,
            String album, long durationMs, long positionMs, String artPath) {
        Song next = new Song();
        next.active = active;
        next.playing = playing;
        next.title = title == null ? "" : title;
        next.artist = artist == null ? "" : artist;
        next.album = album == null ? "" : album;
        next.durationMs = durationMs;
        next.positionMs = positionMs;
        next.at = SystemClock.elapsedRealtime();
        next.artPath = artPath;
        Song last = song;
        boolean same = Objects.equals(artPath, last.artPath);
        next.art = same ? last.art : decode(artPath);
        next.smallArt = same ? last.smallArt : shrink(next.art);
        main.post(() -> apply(next));
    }

    private static Bitmap decode(String path) {
        if (path == null) {
            return null;
        }
        BitmapFactory.Options bounds = new BitmapFactory.Options();
        bounds.inJustDecodeBounds = true;
        BitmapFactory.decodeFile(path, bounds);
        int sample = 1;
        while (Math.max(bounds.outWidth, bounds.outHeight) / (sample * 2) >= ART_SIZE) {
            sample *= 2;
        }
        BitmapFactory.Options options = new BitmapFactory.Options();
        options.inSampleSize = sample;
        Bitmap art = BitmapFactory.decodeFile(path, options);
        if (art == null) {
            Log.w(TAG, "the cover could not be read");
        }
        return art;
    }

    private static Bitmap shrink(Bitmap art) {
        if (art == null) {
            return null;
        }
        float scale = (float) WIDGET_ART_SIZE / Math.max(art.getWidth(), art.getHeight());
        if (scale >= 1f) {
            return art;
        }
        return Bitmap.createScaledBitmap(art, Math.max(1, Math.round(art.getWidth() * scale)),
                Math.max(1, Math.round(art.getHeight() * scale)), true);
    }

    /** What the widget last showed, so it is redrawn only on a change. */
    private static String widgetShows;

    /**
     * Draws the home screen widget as the song now is, or idle (the app's
     * name, and a tap opens it) when nothing plays or {@code idle}.
     */
    static void showWidget(Context context, boolean idle) {
        Song now = song;
        boolean active = now.active && !idle;
        String shows = active
                ? now.playing + "\n" + now.title + "\n" + now.artist + "\n" + now.artPath
                : "";
        AppWidgetManager manager = AppWidgetManager.getInstance(context);
        ComponentName widget = new ComponentName(context, NowPlayingWidget.class);
        try {
            if (manager.getAppWidgetIds(widget).length == 0) {
                widgetShows = null;
                return;
            }
            if (shows.equals(widgetShows)) {
                return;
            }
            RemoteViews views = new RemoteViews(context.getPackageName(), R.layout.widget);
            PendingIntent open = PendingIntent.getActivity(context, 0,
                    new Intent(context, MainActivity.class).setAction(Intent.ACTION_MAIN)
                            .addCategory(Intent.CATEGORY_LAUNCHER),
                    PendingIntent.FLAG_IMMUTABLE);
            views.setOnClickPendingIntent(android.R.id.background, open);
            if (active) {
                views.setTextViewText(R.id.widget_title, now.title);
                views.setTextViewText(R.id.widget_artist, now.artist);
                if (now.smallArt != null) {
                    views.setImageViewBitmap(R.id.widget_art, now.smallArt);
                } else {
                    views.setImageViewResource(R.id.widget_art, R.mipmap.ic_launcher);
                }
                views.setImageViewResource(R.id.widget_play, now.playing
                        ? android.R.drawable.ic_media_pause : android.R.drawable.ic_media_play);
                views.setContentDescription(R.id.widget_play,
                        context.getString(now.playing ? R.string.pause : R.string.play));
                views.setOnClickPendingIntent(R.id.widget_play,
                        action(context, now.playing ? ACTION_PAUSE : ACTION_PLAY));
                views.setOnClickPendingIntent(R.id.widget_previous,
                        action(context, ACTION_PREVIOUS));
                views.setOnClickPendingIntent(R.id.widget_next, action(context, ACTION_NEXT));
                views.setViewVisibility(R.id.widget_previous, View.VISIBLE);
                views.setViewVisibility(R.id.widget_next, View.VISIBLE);
            } else {
                // Nothing plays here: Play opens the app, where the queue is.
                // Every view is set: the home screen keeps what a drawing
                // leaves out from the one before.
                views.setTextViewText(R.id.widget_title, context.getString(R.string.app_name));
                views.setTextViewText(R.id.widget_artist, context.getString(R.string.widget_idle));
                views.setImageViewResource(R.id.widget_art, R.mipmap.ic_launcher);
                views.setImageViewResource(R.id.widget_play, android.R.drawable.ic_media_play);
                views.setContentDescription(R.id.widget_play, context.getString(R.string.play));
                views.setOnClickPendingIntent(R.id.widget_play, open);
                views.setViewVisibility(R.id.widget_previous, View.GONE);
                views.setViewVisibility(R.id.widget_next, View.GONE);
            }
            manager.updateAppWidget(widget, views);
            widgetShows = shows;
        } catch (RuntimeException e) {
            Log.w(TAG, "the widget could not be drawn: " + e);
        }
    }

    /** A press for this service, from the notification or the widget. */
    private static PendingIntent action(Context context, String action) {
        Intent intent = new Intent(context, PlaybackService.class).setAction(action);
        return PendingIntent.getService(context, 0, intent, PendingIntent.FLAG_IMMUTABLE);
    }

    /** From the activity's onCreate, before the library can call {@link #update}. */
    static void attach(Context activity) {
        app = activity.getApplicationContext();
    }

    /**
     * Whether a song plays here, or will once a call ends, which keeps the
     * process without its activity.
     */
    static boolean keepsProcess() {
        return running != null && song.active && (song.playing || resumeOnFocus);
    }

    /** On Android's UI thread. */
    private static void apply(Song next) {
        Song last = song;
        song = next;
        if (!next.active) {
            main.removeCallbacks(endPause);
            resumeOnFocus = false;
            letGo();
            if (session != null) {
                session.setActive(false);
                session.release();
                session = null;
            }
            // A start on its way still has to come to the foreground before
            // it ends, or Android ends the app (onStartCommand stops it).
            if (!starting) {
                app.stopService(new Intent(app, PlaybackService.class));
            }
            showWidget(app, false);
            return;
        }
        MediaSession session = session();
        if (!last.active || !next.title.equals(last.title) || !next.artist.equals(last.artist)
                || !next.album.equals(last.album) || next.durationMs != last.durationMs
                || next.art != last.art) {
            MediaMetadata.Builder metadata = new MediaMetadata.Builder()
                    .putString(MediaMetadata.METADATA_KEY_TITLE, next.title)
                    .putString(MediaMetadata.METADATA_KEY_ARTIST, next.artist)
                    .putString(MediaMetadata.METADATA_KEY_ALBUM, next.album)
                    .putLong(MediaMetadata.METADATA_KEY_DURATION, next.durationMs);
            if (next.art != null) {
                metadata.putBitmap(MediaMetadata.METADATA_KEY_ALBUM_ART, next.art);
            }
            session.setMetadata(metadata.build());
        }
        session.setPlaybackState(new PlaybackState.Builder()
                .setActions(PlaybackState.ACTION_PLAY | PlaybackState.ACTION_PAUSE
                        | PlaybackState.ACTION_PLAY_PAUSE | PlaybackState.ACTION_STOP
                        | PlaybackState.ACTION_SKIP_TO_NEXT
                        | PlaybackState.ACTION_SKIP_TO_PREVIOUS
                        | PlaybackState.ACTION_SEEK_TO)
                .setState(next.playing ? PlaybackState.STATE_PLAYING : PlaybackState.STATE_PAUSED,
                        next.positionMs, next.playing ? 1f : 0f, next.at)
                .build());
        if (!session.isActive()) {
            session.setActive(true);
        }

        if (next.playing) {
            main.removeCallbacks(endPause);
            // Only as it starts: an update on the way while another app takes
            // the focus must not take it back.
            if (!last.playing) {
                resumeOnFocus = false;
                requestFocus();
            }
            listenForNoisy(true);
            if (running == null && !starting) {
                MainActivity.askToNotify();
                starting = true;
                try {
                    app.startForegroundService(new Intent(app, PlaybackService.class));
                } catch (RuntimeException e) {
                    // Android lets a background app start one only in some
                    // cases, such as a press on its notification.
                    starting = false;
                    Log.w(TAG, "the playback service could not start: " + e);
                }
            }
        } else {
            if (!resumeOnFocus) {
                letGo();
            }
            if (!last.active || last.playing) {
                main.removeCallbacks(endPause);
                main.postDelayed(endPause, PAUSED_FOR);
            }
        }
        if (running != null) {
            running.post();
        }
        showWidget(app, false);
    }

    /** Ends the notification after a long pause. */
    private static final Runnable endPause = new Runnable() {
        @Override
        public void run() {
            if (resumeOnFocus) {
                // A long call: the music goes on after it.
                main.postDelayed(this, PAUSED_FOR);
                return;
            }
            Log.i(TAG, "paused for a while: ending the playback service");
            letGo();
            if (app != null && !starting) {
                app.stopService(new Intent(app, PlaybackService.class));
            }
        }
    };

    /** The listener paused, so nothing starts the music but the listener. */
    private static void stayPaused() {
        resumeOnFocus = false;
        if (!song.playing) {
            letGo();
        }
    }

    /** Paused for good: other apps' sound and the headphones no longer matter. */
    private static void letGo() {
        abandonFocus();
        listenForNoisy(false);
    }

    private static MediaSession session() {
        if (session == null) {
            session = new MediaSession(app, "Sirensong");
            session.setCallback(new MediaSession.Callback() {
                @Override
                public void onPlay() {
                    resumeOnFocus = false;
                    nativeCommand(PLAY, 0);
                }

                @Override
                public void onPause() {
                    stayPaused();
                    nativeCommand(PAUSE, 0);
                }

                @Override
                public void onStop() {
                    stayPaused();
                    nativeCommand(PAUSE, 0);
                }

                @Override
                public void onSkipToNext() {
                    nativeCommand(NEXT, 0);
                }

                @Override
                public void onSkipToPrevious() {
                    nativeCommand(PREVIOUS, 0);
                }

                @Override
                public void onSeekTo(long position) {
                    nativeCommand(SEEK, position);
                }
            }, main);
            Intent open = new Intent(app, MainActivity.class);
            session.setSessionActivity(PendingIntent.getActivity(app, 0, open,
                    PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT));
        }
        return session;
    }

    private static void requestFocus() {
        if (focusHeld && !focusLent) {
            return;
        }
        AudioManager audio = app.getSystemService(AudioManager.class);
        if (focus == null) {
            focus = new AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
                    .setAudioAttributes(new AudioAttributes.Builder()
                            .setUsage(AudioAttributes.USAGE_MEDIA)
                            .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
                            .build())
                    // Android lowers no AAudio stream for a navigation prompt
                    // or a notification sound, and the app has no way to:
                    // the music plays on as loud.
                    .setWillPauseWhenDucked(false)
                    .setOnAudioFocusChangeListener(PlaybackService::focusChanged, main)
                    .build();
        }
        if (audio.requestAudioFocus(focus) == AudioManager.AUDIOFOCUS_REQUEST_GRANTED) {
            focusHeld = true;
            focusLent = false;
        } else {
            // A phone call has it: the music waits. It starts after the call
            // only if the call interrupted it.
            Log.i(TAG, "audio focus refused: pausing");
            resumeOnFocus = focusLent;
            nativeCommand(PAUSE, 0);
        }
    }

    private static void abandonFocus() {
        if (focusHeld && focus != null && app != null) {
            app.getSystemService(AudioManager.class).abandonAudioFocusRequest(focus);
        }
        focusHeld = false;
        focusLent = false;
    }

    private static void focusChanged(int change) {
        switch (change) {
            case AudioManager.AUDIOFOCUS_LOSS:
                Log.i(TAG, "audio focus lost: pausing");
                focusHeld = false;
                focusLent = false;
                stayPaused();
                nativeCommand(PAUSE, 0);
                break;
            case AudioManager.AUDIOFOCUS_LOSS_TRANSIENT:
                Log.i(TAG, "audio focus lost for a while: pausing");
                focusLent = true;
                // Still waiting, if already paused for another.
                resumeOnFocus |= song.playing;
                nativeCommand(PAUSE, 0);
                break;
            case AudioManager.AUDIOFOCUS_GAIN:
                focusLent = false;
                if (resumeOnFocus) {
                    Log.i(TAG, "audio focus back: playing again");
                    resumeOnFocus = false;
                    nativeCommand(PLAY, 0);
                }
                break;
            default:
                break;
        }
    }

    /**
     * Headphones unplugged or a Bluetooth headset gone: pause, and stay so
     * after a call, as the phone's speaker would play.
     */
    private static final BroadcastReceiver noisy = new BroadcastReceiver() {
        @Override
        public void onReceive(Context context, Intent intent) {
            if (AudioManager.ACTION_AUDIO_BECOMING_NOISY.equals(intent.getAction())) {
                Log.i(TAG, "audio output gone: pausing");
                stayPaused();
                nativeCommand(PAUSE, 0);
            }
        }
    };

    private static void listenForNoisy(boolean listen) {
        if (listen == noisyListening || app == null) {
            return;
        }
        noisyListening = listen;
        if (listen) {
            app.registerReceiver(noisy, new IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY),
                    Context.RECEIVER_NOT_EXPORTED);
        } else {
            app.unregisterReceiver(noisy);
        }
    }

    @Override
    public void onCreate() {
        super.onCreate();
        NotificationManager notifications = getSystemService(NotificationManager.class);
        NotificationChannel channel = new NotificationChannel(CHANNEL,
                getString(R.string.playback_channel), NotificationManager.IMPORTANCE_LOW);
        channel.setShowBadge(false);
        notifications.createNotificationChannel(channel);
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        boolean promised = starting;
        starting = false;
        if (!song.active || session == null) {
            // Nothing plays here (a press on a notification left from
            // before, or the music stopped while the service started):
            // there is nothing to show. A service started to come to the
            // foreground must still do so before it ends, or Android ends
            // the app ("did not then call Service.startForeground").
            if (promised && running == null) {
                comeForwardToEnd();
            }
            // A widget drawn before this process began: idle now, so its
            // next press opens the app.
            showWidget(this, false);
            stopSelf();
            return START_NOT_STICKY;
        }
        String action = intent == null ? null : intent.getAction();
        if (ACTION_PLAY.equals(action)) {
            resumeOnFocus = false;
            nativeCommand(PLAY, 0);
        } else if (ACTION_PAUSE.equals(action)) {
            stayPaused();
            nativeCommand(PAUSE, 0);
        } else if (ACTION_NEXT.equals(action)) {
            nativeCommand(NEXT, 0);
        } else if (ACTION_PREVIOUS.equals(action)) {
            nativeCommand(PREVIOUS, 0);
        } else if (ACTION_DISMISS.equals(action)) {
            // Android offers it only while paused; Play may have come since.
            if (!song.playing) {
                Log.i(TAG, "notification dismissed: ending the playback service");
                main.removeCallbacks(endPause);
                resumeOnFocus = false;
                letGo();
                stopSelf();
                return START_NOT_STICKY;
            }
            if (running != null) {
                running.post();
            }
        }
        if (running == null) {
            try {
                startForeground(NOTIFICATION, notification(),
                        ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK);
            } catch (RuntimeException e) {
                Log.w(TAG, "the playback service could not come to the foreground: " + e);
                stopSelf();
                return START_NOT_STICKY;
            }
            running = this;
            Log.i(TAG, "playback service in the foreground");
        }
        return START_NOT_STICKY;
    }

    /**
     * Comes to the foreground with a bare notification, to be stopped at
     * once: what Android asks of a service started for the foreground.
     */
    private void comeForwardToEnd() {
        try {
            startForeground(NOTIFICATION, new Notification.Builder(this, CHANNEL)
                            .setSmallIcon(R.drawable.ic_notification)
                            .setContentTitle(getString(R.string.playback_channel))
                            .build(),
                    ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK);
            stopForeground(STOP_FOREGROUND_REMOVE);
        } catch (RuntimeException e) {
            Log.w(TAG, "the playback service could not come to the foreground: " + e);
        }
    }

    /** Shows the notification as the song now is. */
    private void post() {
        getSystemService(NotificationManager.class).notify(NOTIFICATION, notification());
    }

    private Notification notification() {
        Song now = song;
        Notification.Builder builder = new Notification.Builder(this, CHANNEL)
                .setSmallIcon(R.drawable.ic_notification)
                .setContentTitle(now.title)
                .setContentText(now.artist)
                .setSubText(now.album)
                .setLargeIcon(now.art)
                .setContentIntent(session.getController().getSessionActivity())
                .setDeleteIntent(action(ACTION_DISMISS))
                .setVisibility(Notification.VISIBILITY_PUBLIC)
                .setCategory(Notification.CATEGORY_TRANSPORT)
                .setShowWhen(false)
                .setOnlyAlertOnce(true)
                .setOngoing(now.playing)
                .addAction(button(android.R.drawable.ic_media_previous, R.string.previous,
                        ACTION_PREVIOUS))
                .addAction(now.playing
                        ? button(android.R.drawable.ic_media_pause, R.string.pause, ACTION_PAUSE)
                        : button(android.R.drawable.ic_media_play, R.string.play, ACTION_PLAY))
                .addAction(button(android.R.drawable.ic_media_next, R.string.next, ACTION_NEXT))
                .setStyle(new Notification.MediaStyle()
                        .setMediaSession(session.getSessionToken())
                        .setShowActionsInCompactView(0, 1, 2));
        return builder.build();
    }

    private Notification.Action button(int icon, int label, String action) {
        return new Notification.Action.Builder(Icon.createWithResource(this, icon),
                getString(label), action(action)).build();
    }

    private PendingIntent action(String action) {
        return action(this, action);
    }

    @Override
    public void onDestroy() {
        if (running == this) {
            running = null;
        }
        starting = false;
        stopForeground(STOP_FOREGROUND_REMOVE);
        Log.i(TAG, "playback service ended");
        super.onDestroy();
        if (MainActivity.gone) {
            // Nothing is left to show or play.
            MainActivity.endProcess(getApplicationContext());
        }
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }
}
