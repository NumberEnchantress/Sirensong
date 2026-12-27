package io.github.numberenchantress.sirensong;

import android.appwidget.AppWidgetManager;
import android.appwidget.AppWidgetProvider;
import android.content.Context;

/**
 * The home screen widget: the song playing, its cover, and Previous,
 * Play/Pause and Next. PlaybackService draws it; this only asks for a
 * drawing when the home screen places or restores one.
 */
public class NowPlayingWidget extends AppWidgetProvider {
    @Override
    public void onUpdate(Context context, AppWidgetManager manager, int[] ids) {
        PlaybackService.showWidget(context, false);
    }
}
