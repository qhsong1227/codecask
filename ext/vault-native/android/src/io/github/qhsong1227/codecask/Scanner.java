package io.github.qhsong1227.codecask;

import android.annotation.SuppressLint;
import android.content.Context;
import android.graphics.ImageFormat;
import android.graphics.Matrix;
import android.graphics.RectF;
import android.graphics.SurfaceTexture;
import android.hardware.camera2.CameraCaptureSession;
import android.hardware.camera2.CameraCharacteristics;
import android.hardware.camera2.CameraDevice;
import android.hardware.camera2.CameraManager;
import android.hardware.camera2.CaptureRequest;
import android.hardware.camera2.params.StreamConfigurationMap;
import android.media.Image;
import android.media.ImageReader;
import android.os.Handler;
import android.os.HandlerThread;
import android.util.Size;
import android.view.Surface;
import android.view.TextureView;
import android.view.View;
import android.widget.FrameLayout;
import com.google.zxing.qrcode.QRCodeReader;
import java.nio.ByteBuffer;
import java.util.Arrays;
import java.util.function.BiConsumer;

/**
 * The back camera's picture, filling the view, read for QR codes on the device. It runs while the
 * view is on screen and lets the camera go otherwise. {@code events} gets {@code "code"} with each
 * new text, and {@code "error"} with a message when there is no picture; any thread. The app asks
 * for the camera's permission before it makes the view.
 */
@SuppressLint("ViewConstructor")
public final class Scanner extends FrameLayout implements TextureView.SurfaceTextureListener {
    /** Enough for a dense code on a screen, light enough to read many times a second. */
    private static final int WANTED_WIDTH = 1280;

    private static final int WANTED_HEIGHT = 720;

    private final BiConsumer<Object, Object> events;
    private final TextureView preview;
    private final Handler main;

    // The UI thread's.
    private HandlerThread thread;
    private Handler worker;
    private CameraDevice camera;
    private ImageReader reader;
    private Size size;
    private int sensorOrientation;
    /** Counts the runs, so a late callback of an earlier one is known. */
    private int run;

    // The worker's.
    private final QRCodeReader decoder = new QRCodeReader();
    private byte[] luminance = new byte[0];
    private boolean invert;

    /** The last code told, so one in view is told once. */
    private volatile String told;

    public Scanner(Context context, BiConsumer<Object, Object> events) {
        super(context);
        this.events = events;
        main = new Handler(context.getMainLooper());
        preview = new TextureView(context);
        preview.setSurfaceTextureListener(this);
        addView(preview, new LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT));
    }

    /** Tells the code in view again when it is seen next. */
    public void resume() {
        told = null;
    }

    @Override
    protected void onWindowVisibilityChanged(int visibility) {
        super.onWindowVisibilityChanged(visibility);
        if (visibility == View.VISIBLE) start();
        else stop();
    }

    @Override
    protected void onDetachedFromWindow() {
        stop();
        super.onDetachedFromWindow();
    }

    @Override
    public void onSurfaceTextureAvailable(SurfaceTexture texture, int width, int height) {
        start();
    }

    @Override
    public void onSurfaceTextureSizeChanged(SurfaceTexture texture, int width, int height) {
        fit();
    }

    @Override
    public boolean onSurfaceTextureDestroyed(SurfaceTexture texture) {
        stop();
        return true;
    }

    @Override
    public void onSurfaceTextureUpdated(SurfaceTexture texture) {}

    /** Stops the camera. */
    public void stop() {
        run++;
        if (camera != null) {
            camera.close();
            camera = null;
        }
        if (reader != null) {
            reader.close();
            reader = null;
        }
        if (thread != null) {
            thread.quitSafely();
            thread = null;
            worker = null;
        }
    }

    @SuppressLint("MissingPermission")
    private void start() {
        if (thread != null || !preview.isAvailable() || getWindowVisibility() != View.VISIBLE) return;
        told = null;
        CameraManager manager = getContext().getSystemService(CameraManager.class);
        try {
            String id = backCamera(manager);
            if (id == null) {
                events.accept("error", "no camera");
                return;
            }
            CameraCharacteristics about = manager.getCameraCharacteristics(id);
            StreamConfigurationMap streams = about.get(CameraCharacteristics.SCALER_STREAM_CONFIGURATION_MAP);
            Integer orientation = about.get(CameraCharacteristics.SENSOR_ORIENTATION);
            sensorOrientation = orientation == null ? 90 : orientation;
            size = choose(streams.getOutputSizes(ImageFormat.YUV_420_888));
            fit();

            thread = new HandlerThread("scanner");
            thread.start();
            worker = new Handler(thread.getLooper());
            reader = ImageReader.newInstance(size.getWidth(), size.getHeight(), ImageFormat.YUV_420_888, 2);
            reader.setOnImageAvailableListener(this::read, worker);
            int started = run;
            manager.openCamera(
                    id,
                    new CameraDevice.StateCallback() {
                        @Override
                        public void onOpened(CameraDevice device) {
                            if (started != run) {
                                device.close();
                                return;
                            }
                            camera = device;
                            show(device, started);
                        }

                        @Override
                        public void onDisconnected(CameraDevice device) {
                            lost(device, started, "the camera was taken by another app");
                        }

                        @Override
                        public void onError(CameraDevice device, int error) {
                            lost(device, started, "camera error " + error);
                        }
                    },
                    main);
        } catch (Exception e) {
            stop();
            events.accept("error", e.toString());
        }
    }

    private void lost(CameraDevice device, int started, String message) {
        device.close();
        if (started != run) return;
        stop();
        events.accept("error", message);
    }

    @SuppressWarnings("deprecation")
    private void show(CameraDevice device, int started) {
        try {
            SurfaceTexture texture = preview.getSurfaceTexture();
            texture.setDefaultBufferSize(size.getWidth(), size.getHeight());
            Surface screen = new Surface(texture);
            CaptureRequest.Builder request = device.createCaptureRequest(CameraDevice.TEMPLATE_PREVIEW);
            request.addTarget(screen);
            request.addTarget(reader.getSurface());
            request.set(CaptureRequest.CONTROL_AF_MODE, CaptureRequest.CONTROL_AF_MODE_CONTINUOUS_PICTURE);
            device.createCaptureSession(
                    Arrays.asList(screen, reader.getSurface()),
                    new CameraCaptureSession.StateCallback() {
                        @Override
                        public void onConfigured(CameraCaptureSession session) {
                            if (started != run) return;
                            try {
                                session.setRepeatingRequest(request.build(), null, null);
                            } catch (Exception e) {
                                lost(device, started, e.toString());
                            }
                        }

                        @Override
                        public void onConfigureFailed(CameraCaptureSession session) {
                            lost(device, started, "the camera cannot show its picture");
                        }
                    },
                    main);
        } catch (Exception e) {
            lost(device, started, e.toString());
        }
    }

    private static String backCamera(CameraManager manager) throws Exception {
        String any = null;
        for (String id : manager.getCameraIdList()) {
            Integer facing = manager.getCameraCharacteristics(id).get(CameraCharacteristics.LENS_FACING);
            if (facing != null && facing == CameraCharacteristics.LENS_FACING_BACK) return id;
            if (any == null) any = id;
        }
        return any;
    }

    /** The size nearest the wanted one. */
    static Size choose(Size[] sizes) {
        Size best = sizes[0];
        for (Size candidate : sizes) {
            if (distance(candidate) < distance(best)) best = candidate;
        }
        return best;
    }

    private static int distance(Size size) {
        return Math.abs(size.getWidth() - WANTED_WIDTH) + Math.abs(size.getHeight() - WANTED_HEIGHT);
    }

    /**
     * Fills the view with the picture, cropped, upright. The texture is stretched over the view as if
     * the device were held in its natural orientation: this undoes the stretch, then the turn.
     */
    private void fit() {
        float width = preview.getWidth();
        float height = preview.getHeight();
        if (size == null || width == 0 || height == 0 || getDisplay() == null) return;
        boolean sideways = sensorOrientation % 180 != 0;
        float pictureWidth = sideways ? size.getHeight() : size.getWidth();
        float pictureHeight = sideways ? size.getWidth() : size.getHeight();
        int rotation = getDisplay().getRotation();
        boolean turned = rotation == Surface.ROTATION_90 || rotation == Surface.ROTATION_270;
        float scale = turned
                ? Math.max(width / pictureHeight, height / pictureWidth)
                : Math.max(width / pictureWidth, height / pictureHeight);
        float x = width / 2;
        float y = height / 2;
        RectF picture = new RectF(
                x - pictureWidth / 2, y - pictureHeight / 2, x + pictureWidth / 2, y + pictureHeight / 2);
        Matrix matrix = new Matrix();
        matrix.setRectToRect(new RectF(0, 0, width, height), picture, Matrix.ScaleToFit.FILL);
        matrix.postScale(scale, scale, x, y);
        matrix.postRotate(-90 * rotation, x, y);
        preview.setTransform(matrix);
    }

    /** Reads the newest frame. Worker thread. */
    private void read(ImageReader source) {
        String text;
        try (Image image = source.acquireLatestImage()) {
            if (image == null) return;
            Image.Plane plane = image.getPlanes()[0];
            int width = image.getWidth();
            int height = image.getHeight();
            int stride = plane.getRowStride();
            ByteBuffer buffer = plane.getBuffer();
            // The last row may end before its stride does.
            if (luminance.length != stride * height) luminance = new byte[stride * height];
            buffer.get(luminance, 0, Math.min(buffer.remaining(), luminance.length));
            // Dark mode pages show light codes on dark: every other frame is read inverted.
            invert = !invert;
            text = Frames.decode(decoder, luminance, stride, width, height, invert);
        } catch (IllegalStateException e) {
            // The reader closed under us: the scanner is stopping.
            return;
        }
        if (text != null && !text.equals(told)) {
            told = text;
            events.accept("code", text);
        }
    }
}
