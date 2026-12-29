package io.github.qhsong1227.codecask;

import com.google.zxing.BinaryBitmap;
import com.google.zxing.LuminanceSource;
import com.google.zxing.PlanarYUVLuminanceSource;
import com.google.zxing.ReaderException;
import com.google.zxing.common.HybridBinarizer;
import com.google.zxing.qrcode.QRCodeReader;

/** Reads QR codes in the camera's pictures. Without Android's classes, so it is tested on a computer. */
final class Frames {
    private Frames() {}

    /**
     * The text of the QR code in a picture, or null. {@code luminance} is a row of {@code stride}
     * bytes per line; {@code invert} reads light codes on dark.
     */
    static String decode(
            QRCodeReader decoder, byte[] luminance, int stride, int width, int height, boolean invert) {
        LuminanceSource source =
                new PlanarYUVLuminanceSource(luminance, stride, height, 0, 0, width, height, false);
        if (invert) source = source.invert();
        try {
            return decoder.decode(new BinaryBitmap(new HybridBinarizer(source))).getText();
        } catch (ReaderException e) {
            return null;
        } finally {
            decoder.reset();
        }
    }
}
