package io.github.qhsong1227.codecask;

import com.google.zxing.BarcodeFormat;
import com.google.zxing.common.BitMatrix;
import com.google.zxing.qrcode.QRCodeReader;
import com.google.zxing.qrcode.QRCodeWriter;
import java.util.Arrays;
import java.util.Random;

/** Draws codes into camera-like pictures and reads them back: {@code build.sh test}. */
public final class FramesTest {
    private static final String TEXT =
            "otpauth://totp/Example%3Adana%40example.com?secret=JBSWY3DPEHPK3PXPJBSWY3DPEHPK3PXP&issuer=Example";
    private static final int WIDTH = 1280;
    private static final int HEIGHT = 720;
    private static final int STRIDE = 1344;

    /** A picture with a code of {@code size} pixels turned by {@code degrees}. */
    private static byte[] picture(int size, double degrees, boolean lightOnDark, int noise) throws Exception {
        BitMatrix code = new QRCodeWriter().encode(TEXT, BarcodeFormat.QR_CODE, size, size);
        byte[] out = new byte[STRIDE * HEIGHT];
        Arrays.fill(out, (byte) (lightOnDark ? 30 : 220));
        double cos = Math.cos(Math.toRadians(degrees));
        double sin = Math.sin(Math.toRadians(degrees));
        Random random = new Random(1);
        for (int y = 0; y < HEIGHT; y++) {
            for (int x = 0; x < WIDTH; x++) {
                double dx = x - WIDTH / 2.0;
                double dy = y - HEIGHT / 2.0;
                int u = (int) Math.floor(dx * cos + dy * sin + size / 2.0);
                int v = (int) Math.floor(-dx * sin + dy * cos + size / 2.0);
                boolean dark = u >= 0 && v >= 0 && u < size && v < size && code.get(u, v);
                int value = dark != lightOnDark ? 45 : 215;
                out[y * STRIDE + x] = (byte) Math.max(0, Math.min(255, value + random.nextInt(2 * noise + 1) - noise));
            }
        }
        return out;
    }

    private static void check(String what, String expected, String actual) {
        if (!java.util.Objects.equals(expected, actual)) throw new AssertionError(what + ": " + actual);
        System.out.println("ok  " + what);
    }

    public static void main(String[] args) throws Exception {
        QRCodeReader decoder = new QRCodeReader();
        for (int degrees : new int[] {0, 12, 90, 180, 270}) {
            byte[] picture = picture(420, degrees, false, 20);
            check("turned " + degrees, TEXT, Frames.decode(decoder, picture, STRIDE, WIDTH, HEIGHT, false));
        }
        byte[] small = picture(200, 5, false, 10);
        check("small", TEXT, Frames.decode(decoder, small, STRIDE, WIDTH, HEIGHT, false));
        byte[] inverted = picture(420, 0, true, 20);
        check("light on dark", TEXT, Frames.decode(decoder, inverted, STRIDE, WIDTH, HEIGHT, true));
        byte[] empty = new byte[STRIDE * HEIGHT];
        check("nothing", null, Frames.decode(decoder, empty, STRIDE, WIDTH, HEIGHT, false));
    }
}
