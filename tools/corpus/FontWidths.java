import java.awt.Font;
import java.awt.font.FontRenderContext;
import java.io.ByteArrayOutputStream;
import java.nio.file.Files;
import java.nio.file.Path;

/**
 * Writes crates/diagram-scene/src/measure/noto.bin and serif.bin: the widths Java gives the letters of its fonts SansSerif and Serif
 * where these are Noto Sans and Noto Serif, with the fonts Java falls back to for letters they have not.
 * Usage: java -Djava.awt.headless=true FontWidths.java SansSerif noto.bin
 */
public class FontWidths {
    private static final int[][] RANGES = {
        {0x20, 0x52f}, {0xe00, 0xe7f}, {0x1e00, 0x1eff}, {0x2000, 0x27bf}, {0x3000, 0x30ff}, {0x1f300, 0x1faff}
    };
    /** Marks a width in 1/2048 em; the others are in 1/1000 em. */
    private static final int FINE = 0x8000;

    public static void main(String[] args) throws Exception {
        var context = new FontRenderContext(null, true, true);
        var bytes = new ByteArrayOutputStream();
        for (int style : new int[] {Font.PLAIN, Font.BOLD, Font.ITALIC, Font.BOLD | Font.ITALIC}) {
            var font = new Font(args[0], style, 1000);
            for (int[] range : RANGES) {
                for (int letter = range[0]; letter <= range[1]; letter++) {
                    var width = font.getStringBounds(Character.toString(letter), context).getWidth();
                    int units = encode(width);
                    bytes.write(units & 0xff);
                    bytes.write(units >> 8);
                }
            }
        }
        Files.write(Path.of(args[1]), bytes.toByteArray());
    }

    private static int encode(double width) {
        boolean isWhole = Math.abs(width - Math.rint(width)) < 1e-3;
        return isWhole ? (int) Math.rint(width) : (int) Math.rint(width * 2.048) | FINE;
    }
}
