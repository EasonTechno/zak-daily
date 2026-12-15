package com.zakdaily.app;

import android.Manifest;
import android.app.AlarmManager;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.PackageManager;
import android.os.Build;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.util.HashMap;
import java.util.Map;
import java.util.concurrent.Executor;
import java.util.concurrent.Executors;

/** Use one inexact alarm for the next group of tasks. Re-arm it after boot or upgrade. */
public final class ReminderReceiver extends BroadcastReceiver {
    private static final String CHANNEL = "tasks";
    private static final int FLAGS = PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT;
    private static final Executor QUEUE = Executors.newSingleThreadExecutor();

    static boolean allowed(Context context) {
        if (Build.VERSION.SDK_INT >= 33 && context.checkSelfPermission(
                Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) return false;
        NotificationManager manager = context.getSystemService(NotificationManager.class);
        NotificationChannel channel = manager.getNotificationChannel(CHANNEL);
        return manager.areNotificationsEnabled()
                && (channel == null || channel.getImportance() != NotificationManager.IMPORTANCE_NONE);
    }

    static void update(Context context, String json) {
        Context app = context.getApplicationContext();
        QUEUE.execute(() -> sync(app, json));
    }

    @Override
    public void onReceive(Context context, Intent intent) {
        PendingResult pending = goAsync();
        QUEUE.execute(() -> {
            try {
                sync(context, null);
            } finally {
                pending.finish();
            }
        });
    }

    private static void sync(Context context, String replacement) {
        SharedPreferences prefs = context.getSharedPreferences("reminders", Context.MODE_PRIVATE);
        JSONArray future = new JSONArray();
        long now = System.currentTimeMillis();
        long next = Long.MAX_VALUE;
        boolean enabled = allowed(context);
        try {
            JSONArray previous = new JSONArray(prefs.getString("queue", "[]"));
            JSONArray tasks = replacement == null ? previous : new JSONArray(replacement);
            Map<String, Long> scheduled = new HashMap<>();
            for (int i = 0; i < previous.length(); i++) {
                JSONObject task = previous.getJSONObject(i);
                scheduled.put(task.getString("id"), task.getLong("at"));
            }
            for (int i = 0; i < tasks.length(); i++) {
                JSONObject task = tasks.getJSONObject(i);
                String id = task.getString("id");
                String title = task.getString("title");
                long at = task.getLong("at");
                if (id.isEmpty() || id.length() > 100 || title.isEmpty() || title.length() > 256) continue;
                if (at > now) {
                    next = Math.min(next, at);
                    future.put(new JSONObject().put("id", id).put("title", title).put("at", at));
                } else if (enabled && at >= now - 3600000L && Long.valueOf(at).equals(scheduled.remove(id))) {
                    // A cancelled or completed task has disappeared from the replacement list.
                    show(context, id, title, at);
                }
            }
        } catch (JSONException malformed) {
            return;
        }
        prefs.edit().putString("queue", future.toString()).commit();
        AlarmManager alarms = context.getSystemService(AlarmManager.class);
        PendingIntent alarm = PendingIntent.getBroadcast(context, 0,
                new Intent(context, ReminderReceiver.class), FLAGS);
        if (!enabled || next == Long.MAX_VALUE) alarms.cancel(alarm);
        else alarms.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, next, alarm);
    }

    private static void show(Context context, String id, String title, long at) {
        NotificationManager manager = context.getSystemService(NotificationManager.class);
        manager.createNotificationChannel(new NotificationChannel(CHANNEL,
                "待办提醒", NotificationManager.IMPORTANCE_DEFAULT));
        Intent open = new Intent(context, MainActivity.class)
                .putExtra("task", id)
                .addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP | Intent.FLAG_ACTIVITY_SINGLE_TOP);
        Notification notice = new Notification.Builder(context, CHANNEL)
                .setSmallIcon(R.drawable.ic_reminder)
                .setContentTitle("待办提醒")
                .setContentText(title)
                .setStyle(new Notification.BigTextStyle().bigText(title))
                .setVisibility(Notification.VISIBILITY_PRIVATE)
                .setWhen(at)
                .setContentIntent(PendingIntent.getActivity(context, id.hashCode(), open, FLAGS))
                .setAutoCancel(true)
                .build();
        try {
            manager.notify(id, 1, notice);
        } catch (SecurityException ignored) {
            // Notification permission may have been revoked while the alarm was pending.
        }
    }
}
