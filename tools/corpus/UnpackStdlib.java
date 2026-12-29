import java.io.*;
import java.nio.file.*;
import java.util.Map;
import net.sourceforge.plantuml.preproc.Stdlib;
import net.sourceforge.plantuml.preproc.spm.SpmChannel;

/** Unpacks the libraries inside plantuml-mit.jar for `diagram-corpus --stdlib`: java -cp plantuml-mit.jar UnpackStdlib.java DIR */
public class UnpackStdlib {
    interface Entry {
        void write(DataInputStream from, Path library) throws IOException;
    }

    public static void main(String[] args) throws IOException {
        for (String name : Stdlib.getAllFolderNames()) {
            if (name.isBlank()) continue;
            Path library = Path.of(args[0]).toAbsolutePath().resolve(name.trim());
            unpackLink(library);
            Map<SpmChannel, Entry> channels = Map.of(
                SpmChannel.SPRITE, UnpackStdlib::unpackSprite,
                SpmChannel.SVG, (from, to) -> save(to, "_svg/" + from.readUTF() + ".svg", from.readUTF().getBytes("UTF-8")),
                SpmChannel.PUML, (from, to) -> save(to, from.readUTF().toLowerCase() + ".puml", readBytes(from, from.readInt())));
            for (var channel : channels.entrySet()) unpack(channel.getKey(), channel.getValue(), library);
        }
    }

    static void unpack(SpmChannel channel, Entry entry, Path library) throws IOException {
        try (InputStream packed = channel.getInternalInputStream(library.getFileName().toString())) {
            if (packed == null) return;
            DataInputStream from = new DataInputStream(new BufferedInputStream(packed));
            int count = from.readInt();
            for (int i = 0; i < count; i++) entry.write(from, library);
        } catch (FileNotFoundException missing) {
            // Not every library has every kind of content.
        }
    }

    static void unpackLink(Path library) throws IOException {
        try (InputStream info = SpmChannel.INFO.getInternalInputStream(library.getFileName().toString())) {
            for (String line : new String(info.readAllBytes(), "UTF-8").split("\n"))
                if (line.startsWith("link=")) save(library, "_link", line.substring(5).trim().getBytes("UTF-8"));
        }
    }

    /** A line with the size, and a line of hexadecimal digits for each row; a byte holds two pixels below each other. */
    static void unpackSprite(DataInputStream from, Path library) throws IOException {
        String name = from.readUTF();
        int width = from.readInt();
        int height = from.readInt();
        byte[] pairs = readBytes(from, width * ((height + 1) / 2));
        StringBuilder text = new StringBuilder(width + "x" + height + "\n");
        for (int y = 0; y < height; y++) {
            for (int x = 0; x < width; x++) {
                int pair = pairs[y / 2 * width + x];
                text.append(Character.forDigit(y % 2 == 0 ? pair >> 4 & 15 : pair & 15, 16));
            }
            text.append('\n');
        }
        save(library, "_sprite/" + name + ".txt", text.toString().getBytes("UTF-8"));
    }

    static byte[] readBytes(DataInputStream from, int count) throws IOException {
        byte[] bytes = new byte[count];
        from.readFully(bytes);
        return bytes;
    }

    static void save(Path library, String name, byte[] bytes) throws IOException {
        Path file = library.resolve(name).normalize();
        if (!file.startsWith(library)) throw new IOException("outside of " + library + ": " + name);
        Files.createDirectories(file.getParent());
        Files.write(file, bytes);
    }
}
