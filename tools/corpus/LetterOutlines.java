import java.awt.Font;
import java.awt.font.FontRenderContext;
import java.awt.font.TextLayout;
import java.awt.geom.PathIterator;
import java.awt.image.BufferedImage;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;

/**
 * Writes crates/diagram-plantuml/src/graphs/letters.txt: the outlines of the letters PlantUML puts into circles, from Java's
 * font Monospaced bold where that is DejaVu Sans Mono, and where PlantUML takes the centre of each to be.
 * A line has a letter, its outline in 1/2048 em and the centres for the sizes 8 to 32 in quarters of a pixel.
 * Usage: java -Djava.awt.headless=true LetterOutlines.java letters.txt
 */
public class LetterOutlines {
    private static final int HALF = 20;

    public static void main(String[] args) throws Exception {
        var lines = new ArrayList<String>();
        for (char letter = '!'; letter <= '~'; letter++) {
            var centres = new ArrayList<String>();
            for (int size = 8; size <= 32; size++) {
                centres.add(findCentre(new Font("Monospaced", Font.BOLD, size), letter));
            }
            lines.add(letter + "\t" + describe(new Font("Monospaced", Font.BOLD, 2048), letter) + "\t" + String.join(" ", centres));
        }
        Files.write(Path.of(args[0]), lines);
    }

    private static String describe(Font font, char letter) {
        var context = new FontRenderContext(null, true, true);
        var path = new TextLayout(Character.toString(letter), font, context).getOutline(null).getPathIterator(null);
        var parts = new ArrayList<String>();
        var numbers = new double[6];
        for (; !path.isDone(); path.next()) {
            int kind = path.currentSegment(numbers);
            int count = kind == PathIterator.SEG_CLOSE ? 0 : kind == PathIterator.SEG_QUADTO ? 4 : 2;
            var part = new StringBuilder().append("MLQCZ".charAt(kind));
            for (int index = 0; index < count; index++) {
                part.append(index == 0 ? "" : ",").append(Math.round(numbers[index]));
            }
            parts.add(part.toString());
        }
        return String.join(" ", parts);
    }

    /** The point with the smallest distance to the farthest painted pixel, as PlantUML's UnusedSpace finds it. */
    private static String findCentre(Font font, char letter) {
        var image = new BufferedImage(2 * HALF, 2 * HALF, BufferedImage.TYPE_INT_RGB);
        var graphics = image.createGraphics();
        graphics.setFont(font);
        graphics.drawString(Character.toString(letter), HALF, HALF);
        var points = new ArrayList<int[]>();
        int left = 2 * HALF, right = 0, top = 2 * HALF, bottom = 0;
        for (int x = 0; x < 2 * HALF; x++) {
            for (int y = 0; y < 2 * HALF; y++) {
                if ((image.getRGB(x, y) & 0xffffff) != 0) {
                    points.add(new int[] {4 * x, 4 * y});
                    left = Math.min(left, x);
                    right = Math.max(right, x);
                    top = Math.min(top, y);
                    bottom = Math.max(bottom, y);
                }
            }
        }
        long least = Long.MAX_VALUE;
        String centre = "0,0";
        for (int x = 4 * left; x <= 4 * right; x++) {
            for (int y = 4 * top; y < 4 * bottom; y++) {
                long farthest = 0;
                for (int[] point : points) {
                    long dx = point[0] - x, dy = point[1] - y;
                    farthest = Math.max(farthest, dx * dx + dy * dy);
                }
                if (farthest < least) {
                    least = farthest;
                    centre = (x - 4 * HALF) + "," + (y - 4 * HALF);
                }
            }
        }
        return centre;
    }
}
