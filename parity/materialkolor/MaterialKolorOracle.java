import androidx.compose.ui.graphics.ColorKt;
import com.materialkolor.hct.Hct;
import com.materialkolor.hct.ViewingConditions;
import com.materialkolor.palettes.TonalPalette;
import java.io.IOException;
import java.lang.reflect.Field;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.function.Predicate;

/**
 * Records the compiled materialkolor 4.1.1 classes' answers for the Rust port in
 * crates/ehviewer-theme: the HCT solver and its tables, tonal palettes and the
 * color scheme of the public {@code dynamicColorScheme} entry point, called with
 * the arguments of the original application (a primary color and optional
 * secondary and tertiary colors, every other parameter at its default).
 *
 * <p>Arguments: the output path and the default mask of the call (the driver reads it from the
 * sources). Output: tab-separated records, doubles as raw IEEE bits in 16 hex digits,
 * colors as 8 hex digits (scheme roles as the 6 digits of their opaque colors).
 */
public final class MaterialKolorOracle {
    /** The roles of the scheme, in the order of the case file and of the Rust port. */
    private static final String[] ROLES = {
        "primary", "onPrimary", "primaryContainer", "onPrimaryContainer", "inversePrimary",
        "secondary", "onSecondary", "secondaryContainer", "onSecondaryContainer",
        "tertiary", "onTertiary", "tertiaryContainer", "onTertiaryContainer",
        "background", "onBackground", "surface", "onSurface", "surfaceVariant",
        "onSurfaceVariant", "surfaceTint", "inverseSurface", "inverseOnSurface",
        "error", "onError", "errorContainer", "onErrorContainer", "outline",
        "outlineVariant", "scrim", "surfaceBright", "surfaceDim", "surfaceContainer",
        "surfaceContainerHigh", "surfaceContainerHighest", "surfaceContainerLow",
        "surfaceContainerLowest", "primaryFixed", "primaryFixedDim", "onPrimaryFixed",
        "onPrimaryFixedVariant", "secondaryFixed", "secondaryFixedDim", "onSecondaryFixed",
        "onSecondaryFixedVariant", "tertiaryFixed", "tertiaryFixedDim", "onTertiaryFixed",
        "onTertiaryFixedVariant",
    };

    /** The bit mask of the parameters the original's call leaves at their defaults. */
    private final int defaulted;
    private final StringBuilder out = new StringBuilder();
    private final Method dynamicColorScheme;
    private final Method boxColor;
    private final Method toArgb;
    private final Method[] getters = new Method[ROLES.length];

    private MaterialKolorOracle(int defaulted) throws ReflectiveOperationException {
        this.defaulted = defaulted;
        Class<?> file = Class.forName("com.materialkolor.DynamicColorSchemeKt");
        Class<?> scheme = Class.forName("androidx.compose.material3.ColorScheme");
        Class<?> color = Class.forName("androidx.compose.ui.graphics.Color");
        // The overload taking the primary color, with the synthetic default mask and marker last.
        dynamicColorScheme = only(file, method -> method.getName().startsWith("dynamicColorScheme-")
            && method.getName().endsWith("$default") && method.getParameterCount() == 15);
        boxColor = color.getMethod("box-impl", long.class);
        toArgb = only(Class.forName("androidx.compose.ui.graphics.ColorKt"),
            method -> method.getName().startsWith("toArgb-") && method.getParameterCount() == 1);
        for (int i = 0; i < ROLES.length; i++) {
            String prefix = "get" + Character.toUpperCase(ROLES[i].charAt(0)) + ROLES[i].substring(1) + "-";
            getters[i] = only(scheme, method -> method.getName().startsWith(prefix)
                && method.getParameterCount() == 0 && method.getReturnType() == long.class);
        }
    }

    /** The one declared method of {@code type} that {@code selector} accepts. */
    private static Method only(Class<?> type, Predicate<Method> selector) {
        Method found = null;
        for (Method method : type.getDeclaredMethods()) {
            if (selector.test(method)) {
                if (found != null) {
                    throw new IllegalStateException("ambiguous method of " + type.getName());
                }
                found = method;
            }
        }
        if (found == null) {
            throw new IllegalStateException("missing method of " + type.getName());
        }
        return found;
    }

    private static String bits(double value) {
        return String.format(Locale.ROOT, "%016x", Double.doubleToRawLongBits(value));
    }

    private static String hex(int argb) {
        return String.format(Locale.ROOT, "%08x", argb);
    }

    private void record(Object... fields) {
        for (int i = 0; i < fields.length; i++) {
            out.append(i == 0 ? "" : "\t").append(fields[i]);
        }
        out.append('\n');
    }

    private static String doubles(double[] values) {
        StringBuilder text = new StringBuilder();
        for (double value : values) {
            text.append(text.length() == 0 ? "" : ",").append(bits(value));
        }
        return text.toString();
    }

    private static double[] flatten(Object matrix) {
        double[][] rows = (double[][]) matrix;
        double[] flat = new double[rows.length * rows[0].length];
        for (int row = 0; row < rows.length; row++) {
            System.arraycopy(rows[row], 0, flat, row * rows[0].length, rows[row].length);
        }
        return flat;
    }

    private static Object field(Class<?> type, String name) throws ReflectiveOperationException {
        Field field = type.getDeclaredField(name);
        field.setAccessible(true);
        return field.get(null);
    }

    private void tables() throws ReflectiveOperationException {
        ViewingConditions vc = ViewingConditions.Companion.getDEFAULT();
        double[] rgbD = vc.getRgbD();
        record("viewing_conditions", bits(vc.getN()), bits(vc.getAw()), bits(vc.getNbb()), bits(vc.getNcb()),
            bits(vc.getC()), bits(vc.getNc()), bits(rgbD[0]), bits(rgbD[1]), bits(rgbD[2]), bits(vc.getFl()),
            bits(vc.getFlRoot()), bits(vc.getZ()));
        Class<?> solver = Class.forName("com.materialkolor.hct.HctSolver");
        record("table", "critical_planes", doubles((double[]) field(solver, "CRITICAL_PLANES")));
        record("table", "scaled_discount_from_linrgb", doubles(flatten(field(solver, "SCALED_DISCOUNT_FROM_LINRGB"))));
        record("table", "linrgb_from_scaled_discount", doubles(flatten(field(solver, "LINRGB_FROM_SCALED_DISCOUNT"))));
    }

    private void hct(int argb) {
        Hct hct = Hct.Companion.fromInt(argb);
        record("hct", hex(argb), bits(hct.getHue()), bits(hct.getChroma()), bits(hct.getTone()));
    }

    private void solve(double hue, double chroma, double tone) {
        record("solve", bits(hue), bits(chroma), bits(tone), hex(Hct.Companion.from(hue, chroma, tone).toInt()));
    }

    private void palette(String kind, String key, TonalPalette palette) {
        StringBuilder tones = new StringBuilder();
        for (int tone = 0; tone <= 100; tone++) {
            tones.append(tone == 0 ? "" : ",").append(String.format(Locale.ROOT, "%06x", palette.getHct(tone).toInt() & 0xFFFFFF));
        }
        record(kind, key, tones);
    }

    /** One call of the original application's {@code dynamicColorScheme(primary, isDark, isAmoled, secondary, tertiary)}. */
    private void scheme(int primary, Integer secondary, Integer tertiary, boolean dark, boolean amoled)
        throws ReflectiveOperationException {
        Object boxedSecondary = secondary == null ? null : boxColor.invoke(null, ColorKt.Color(secondary));
        Object boxedTertiary = tertiary == null ? null : boxColor.invoke(null, ColorKt.Color(tertiary));
        Object scheme;
        try {
            scheme = dynamicColorScheme.invoke(null, ColorKt.Color(primary), dark, amoled, boxedSecondary, boxedTertiary,
                null, null, null, null, 0.0, null, null, null, defaulted, null);
        } catch (InvocationTargetException e) {
            throw new IllegalStateException(e.getCause());
        }
        StringBuilder colors = new StringBuilder();
        for (int i = 0; i < ROLES.length; i++) {
            int argb = (Integer) toArgb.invoke(null, (Long) getters[i].invoke(scheme));
            if (argb >>> 24 != 0xFF) {
                throw new IllegalStateException("translucent " + ROLES[i]);
            }
            colors.append(i == 0 ? "" : ",").append(String.format(Locale.ROOT, "%06x", argb & 0xFFFFFF));
        }
        record("scheme", hex(primary), secondary == null ? "-" : hex(secondary), tertiary == null ? "-" : hex(tertiary),
            dark ? 1 : 0, amoled ? 1 : 0, colors);
    }

    private static int hsl(double hue, double saturation, double lightness) {
        double chroma = (1.0 - Math.abs(2.0 * lightness - 1.0)) * saturation;
        double sector = hue / 60.0;
        double x = chroma * (1.0 - Math.abs(sector % 2.0 - 1.0));
        double[][] corners = {{chroma, x, 0}, {x, chroma, 0}, {0, chroma, x}, {0, x, chroma}, {x, 0, chroma}, {chroma, 0, x}};
        double[] rgb = corners[Math.min(5, (int) sector)];
        double offset = lightness - chroma / 2.0;
        int argb = 0xFF;
        for (double component : rgb) {
            argb = argb << 8 | (int) Math.round((component + offset) * 255.0);
        }
        return argb;
    }

    /** The primary colors of the scheme cases. */
    private static List<Integer> primaries() {
        List<Integer> colors = new ArrayList<>();
        for (int rgb : new int[] {0x000000, 0xFFFFFF, 0x808080, 0x010101, 0xFEFEFE, 0x7F7F7F, 0x111111, 0xEEEEEE,
            0xFF0000, 0x00FF00, 0x0000FF, 0xFFFF00, 0x00FFFF, 0xFF00FF, 0x808090, 0x908080, 0x80A080, 0x7F7F80, 0x8F8F8E,
            0x3A5BA9, 0x8E4585, 0xD2691E, 0x2E8B57, 0x4B6A88, 0xB5651D, 0x3F51B5, 0x9C27B0, 0xE91E63, 0x009688,
            0xFFC107, 0x795548, 0x607D8B, 0x6750A4}) {
            colors.add(0xFF000000 | rgb);
        }
        for (int hue = 0; hue < 360; hue += 20) {
            colors.add(hsl(hue, 0.6, 0.5));
            colors.add(hsl(hue + 10, 0.9, 0.3));
        }
        colors.add(0x803366CC);
        return colors;
    }

    private void run() throws ReflectiveOperationException {
        record("#", "materialkolor oracle", "jdk " + Runtime.version().feature());
        record("roles", String.join(",", ROLES));
        tables();
        List<Integer> primaries = primaries();
        for (int gray = 0; gray < 256; gray += 5) {
            hct(0xFF000000 | gray * 0x010101);
        }
        for (int red = 0; red < 6; red++) {
            for (int green = 0; green < 6; green++) {
                for (int blue = 0; blue < 6; blue++) {
                    hct(0xFF000000 | red * 51 << 16 | green * 51 << 8 | blue * 51);
                }
            }
        }
        for (int color : primaries) {
            hct(color);
        }
        double[] hues = {-400, -30, 0, 30, 60, 90, 120, 150, 180, 210, 240, 270, 300, 330, 360, 400, 725.5, 100000};
        double[] chromas = {0, 0.00005, 3, 12, 36, 70, 130, 200, 300};
        double[] tones = {0, 0.00005, 10, 25, 40, 50, 60, 75, 90, 99, 99.9999, 99.99995, 100};
        for (double hue : hues) {
            for (double chroma : chromas) {
                for (double tone : tones) {
                    solve(hue, chroma, tone);
                }
            }
        }
        for (double[] hueAndChroma : new double[][] {{0, 6}, {25, 84}, {110, 16}, {110, 24}, {200, 8}, {265, 36}, {265, 6},
            {330, 24}, {20.14, 40}, {359.9, 100}}) {
            palette("palette", bits(hueAndChroma[0]) + "," + bits(hueAndChroma[1]),
                TonalPalette.Companion.fromHueAndChroma(hueAndChroma[0], hueAndChroma[1]));
        }
        for (int color : new int[] {0xFF3366CC, 0xFFFFFF00, 0xFF808080, 0xFF000000, 0xFFFFFFFF, 0xFFE91E63, 0xFF00FF00}) {
            palette("palette_argb", hex(color), TonalPalette.Companion.fromInt(color));
        }
        for (int i = 0; i < primaries.size(); i++) {
            int primary = primaries.get(i);
            Integer secondary = primaries.get((i * 7 + 3) % primaries.size());
            Integer tertiary = primaries.get((i * 11 + 5) % primaries.size());
            for (int combination = 0; combination < 4; combination++) {
                Integer second = (combination & 1) == 0 ? null : secondary;
                Integer third = (combination & 2) == 0 ? null : tertiary;
                for (int dark = 0; dark < 2; dark++) {
                    boolean amoled = (i + combination + dark) % 2 == 1;
                    scheme(primary, second, third, dark == 1, amoled);
                    if (i % 4 == 0 && combination == 3) {
                        scheme(primary, second, third, dark == 1, !amoled);
                    }
                }
            }
        }
    }

    public static void main(String[] args) throws IOException, ReflectiveOperationException {
        MaterialKolorOracle oracle = new MaterialKolorOracle(Integer.parseInt(args[1]));
        oracle.run();
        Files.writeString(Path.of(args[0]), oracle.out, StandardCharsets.UTF_8);
    }
}
