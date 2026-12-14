import java.io.BufferedReader;
import java.io.IOException;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.regex.Pattern;
import java.util.regex.PatternSyntaxException;

/**
 * Runs every case of a tab-separated file (escaped pattern, escaped input)
 * through java.util.regex with no flags, as the application compiles a user
 * expression, and prints the pattern, the input and the outcome: M (find()
 * succeeds), N (find() fails) or E (the pattern is rejected).
 */
public final class Oracle {
    private Oracle() {}

    public static void main(String[] args) throws IOException {
        PrintStream out = new PrintStream(System.out, false, StandardCharsets.UTF_8);
        try (BufferedReader reader = Files.newBufferedReader(Path.of(args[0]), StandardCharsets.UTF_8)) {
            String line;
            while ((line = reader.readLine()) != null) {
                String[] fields = line.split("\t", -1);
                String pattern = unescape(fields[0]);
                String input = unescape(fields[1]);
                out.print(line + "\t" + outcome(pattern, input) + "\n");
            }
        }
        out.flush();
    }

    private static String outcome(String pattern, String input) {
        try {
            return Pattern.compile(pattern).matcher(input).find() ? "M" : "N";
        } catch (PatternSyntaxException error) {
            return "E";
        }
    }

    /** Reverses the escaping of the driver: a doubled backslash, backslash t, backslash n and a code point in braces after backslash u. */
    private static String unescape(String text) {
        StringBuilder result = new StringBuilder();
        int index = 0;
        while (index < text.length()) {
            char c = text.charAt(index++);
            if (c != '\\') {
                result.append(c);
                continue;
            }
            char kind = text.charAt(index++);
            switch (kind) {
                case '\\' -> result.append('\\');
                case 't' -> result.append('\t');
                case 'n' -> result.append('\n');
                case 'u' -> {
                    int close = text.indexOf('}', index);
                    result.appendCodePoint(Integer.parseInt(text.substring(index + 1, close), 16));
                    index = close + 1;
                }
                default -> throw new IllegalArgumentException(text);
            }
        }
        return result.toString();
    }
}
