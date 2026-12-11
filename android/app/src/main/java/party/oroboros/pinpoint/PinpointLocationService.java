package party.oroboros.pinpoint;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.pm.PackageManager;
import android.location.Location;
import android.location.LocationListener;
import android.location.LocationManager;
import android.os.BatteryManager;
import android.os.Build;
import android.os.IBinder;
import android.os.Looper;
import android.util.Log;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;

/**
 * User-started foreground service that publishes the current location on a
 * chosen interval while Pinpoint is in the background.
 *
 * <p>Only started from the explicit Profile action. The persistent
 * notification names the interval and the app; stopping it removes both the
 * updates and the notification. No location history is kept on-device.
 */
public class PinpointLocationService extends Service implements LocationListener {
    public static final String ACTION_START = "party.oroboros.pinpoint.START_LOCATION";
    public static final String ACTION_STOP = "party.oroboros.pinpoint.STOP_LOCATION";
    private static final String CHANNEL_ID = "pinpoint_location";
    private static final int NOTIFICATION_ID = 42;

    private static volatile boolean running = false;

    static {
        System.loadLibrary("pinpoint_desktop");
    }

    private static native void nativePublishLocation(double latitude, double longitude, double accuracy);

    private LocationManager locationManager;
    private int intervalSeconds = 60;

    public static boolean isRunning() {
        return running;
    }

    @Override
    public void onCreate() {
        super.onCreate();
        createChannel();
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        if (intent != null && ACTION_STOP.equals(intent.getAction())) {
            stopSelf();
            return START_NOT_STICKY;
        }
        if (!hasLocationPermission()) {
            Log.w("PinpointService", "foreground service started without location permission");
            stopSelf();
            return START_NOT_STICKY;
        }
        if (intent != null) {
            intervalSeconds = Math.max(15, intent.getIntExtra("interval_secs", 60));
        }
        startForeground(NOTIFICATION_ID, buildNotification());
        writeBatteryLevel();
        startUpdates();
        running = true;
        return START_STICKY;
    }

    @Override
    public void onDestroy() {
        running = false;
        if (locationManager != null) {
            try {
                locationManager.removeUpdates(this);
            } catch (Throwable error) {
                Log.w("PinpointService", "removeUpdates failed", error);
            }
            locationManager = null;
        }
        stopForeground(STOP_FOREGROUND_REMOVE);
        super.onDestroy();
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }

    @Override
    public void onLocationChanged(Location location) {
        if (location == null) {
            return;
        }
        writeBatteryLevel();
        try {
            nativePublishLocation(
                location.getLatitude(),
                location.getLongitude(),
                location.getAccuracy()
            );
        } catch (Throwable error) {
            Log.w("PinpointService", "native publish failed", error);
        }
    }

    private void startUpdates() {
        if (locationManager != null) {
            return;
        }
        locationManager = (LocationManager) getSystemService(Context.LOCATION_SERVICE);
        if (locationManager == null) {
            Log.w("PinpointService", "no location manager");
            stopSelf();
            return;
        }
        long minTimeMs = intervalSeconds * 1000L;
        boolean fine = hasFineLocation();
        for (String provider : new String[] {
            LocationManager.GPS_PROVIDER,
            LocationManager.NETWORK_PROVIDER,
            LocationManager.PASSIVE_PROVIDER,
        }) {
            if (LocationManager.GPS_PROVIDER.equals(provider) && !fine) {
                // Approximate-only permission: the network provider still
                // gives a usable city-level fix.
                continue;
            }
            try {
                locationManager.requestLocationUpdates(
                    provider,
                    minTimeMs,
                    0f,
                    this,
                    Looper.getMainLooper()
                );
            } catch (Throwable error) {
                Log.w("PinpointService", "provider " + provider + " unavailable", error);
            }
        }
    }

    /**
     * Writes the battery level to {@code battery.json} in the app's files directory, the
     * file {@code platform::battery_percent} reads for the battery saver. The write goes to
     * a temporary file first, so a reader never sees a half-written value. Failures are
     * logged and never stop location sharing.
     */
    private void writeBatteryLevel() {
        Intent status = registerReceiver(null, new IntentFilter(Intent.ACTION_BATTERY_CHANGED));
        if (status == null) {
            return;
        }
        int level = status.getIntExtra(BatteryManager.EXTRA_LEVEL, -1);
        int scale = status.getIntExtra(BatteryManager.EXTRA_SCALE, -1);
        if (level < 0 || scale <= 0) {
            return;
        }
        int percent = Math.min(100, Math.max(0, Math.round(level * 100f / scale)));
        File directory = getFilesDir();
        File temporary = new File(directory, "battery.json.tmp");
        File target = new File(directory, "battery.json");
        try (FileOutputStream out = new FileOutputStream(temporary)) {
            out.write(("{\"percent\":" + percent + "}").getBytes(StandardCharsets.UTF_8));
        } catch (IOException error) {
            Log.w("PinpointService", "battery level not written", error);
            return;
        }
        if (!temporary.renameTo(target)) {
            Log.w("PinpointService", "battery level not replaced");
        }
    }

    private boolean hasFineLocation() {
        return checkSelfPermission(android.Manifest.permission.ACCESS_FINE_LOCATION)
            == PackageManager.PERMISSION_GRANTED;
    }

    private boolean hasLocationPermission() {
        return hasFineLocation()
            || checkSelfPermission(android.Manifest.permission.ACCESS_COARSE_LOCATION)
                == PackageManager.PERMISSION_GRANTED;
    }

    private void createChannel() {
        NotificationManager manager =
            (NotificationManager) getSystemService(Context.NOTIFICATION_SERVICE);
        if (manager == null) {
            return;
        }
        NotificationChannel channel = new NotificationChannel(
            CHANNEL_ID,
            "Location sharing",
            NotificationManager.IMPORTANCE_LOW
        );
        channel.setDescription("Shows when Pinpoint is publishing your location in the background.");
        manager.createNotificationChannel(channel);
    }

    private Notification buildNotification() {
        return new Notification.Builder(this, CHANNEL_ID)
            .setContentTitle("Pinpoint is sharing your location")
            .setContentText("Every " + intervalSeconds + " seconds. Stop it in Profile & settings.")
            .setSmallIcon(android.R.drawable.ic_menu_mylocation)
            .setOngoing(true)
            .build();
    }
}
