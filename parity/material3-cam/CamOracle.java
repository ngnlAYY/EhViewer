import androidx.compose.material3.internal.colorUtil.Cam;
import androidx.compose.material3.internal.colorUtil.CamUtils;
import androidx.compose.material3.internal.colorUtil.Frame;
import androidx.compose.material3.internal.colorUtil.HctSolver;
import java.io.IOException;
import java.lang.reflect.Field;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Random;
import java.util.Set;
import java.util.StringJoiner;

/**
 * Drives the compiled CAM16 classes of the Material 3 AAR and writes one tab-separated
 * record per call: inputs and outputs as raw IEEE bits, colors as eight hex digits.
 *
 * <p>The tables are read with reflection; every number below comes from the compiled
 * classes. {@code setLuminance} reproduces the six statements of the compiled
 * {@code DynamicTonalPaletteKt.setLuminance-DxMtmZc} (the driver checks its call sequence);
 * the Compose {@code Color} wrapper it also uses is not on the class path.
 */
public final class CamOracle {
    /** Every L* the dynamic palette sets, then boundary and interior values. */
    private static final float[] LSTARS = {
        98f, 96f, 94f, 92f, 87f, 24f, 22f, 17f, 12f, 6f, 4f,
        0f, 100f, 0.00005f, 0.0001f, 0.5f, 1f, 8f, 8.0001f, 20f, 50f, 80f, 99f, 99.9999f,
        99.99995f, -5f, 120f, Float.NaN,
    };
    private static final double[] SOLVE_LSTARS = {
        98, 96, 94, 92, 87, 24, 22, 17, 12, 6, 4, 0, 0.00005, 0.0001, 0.001, 1, 8,
        8.0000001, 50, 99, 99.9999, 99.99995, 100,
    };
    private static final double[] SOLVE_CHROMAS = {0, 0.00005, 0.5, 4, 16, 36, 64, 120, 300};
    private static final float[] GET_CHROMAS = {0f, 1f, 2f, 8f, 16f, 48f, 120f};

    private final StringBuilder out = new StringBuilder();

    public static void main(String[] args) throws Exception {
        if (args.length != 1) {
            throw new IllegalArgumentException("usage: CamOracle <output>");
        }
        CamOracle oracle = new CamOracle();
        oracle.run();
        Files.write(Path.of(args[0]), oracle.out.toString().getBytes(StandardCharsets.UTF_8));
    }

    private void run() throws Exception {
        line("#", "material3-cam oracle", "jdk " + Runtime.version().feature());
        frame();
        tables();
        Set<Integer> colors = colors();
        List<Integer> list = new ArrayList<>(colors);
        for (int argb : list) {
            cam(argb);
        }
        for (int i = 0; i < list.size(); i += 4) {
            xyz(list.get(i));
        }
        for (int i = 0; i < SOLVE_LSTARS.length; i++) {
            line("y_from_lstar", d(SOLVE_LSTARS[i]), d(CamUtils.INSTANCE.yFromLstar(SOLVE_LSTARS[i])));
        }
        double[] grays = {-10, -0.5, 0, 0.00005, 0.5, 4, 8, 8.5, 12.5, 50, 87, 99, 99.9999, 100, 101, 1e9,
            Double.NaN};
        for (double lstar : grays) {
            line("argb_from_lstar", d(lstar), hex(CamUtils.INSTANCE.argbFromLstar(lstar)));
        }
        int[] neutralVariants = {0xFF79747E, 0xFF74777F, 0xFF8B8D98};
        for (int argb : neutralVariants) {
            for (float lstar : LSTARS) {
                line("set_luminance", hex(argb), f(lstar), hex(setLuminance(argb, lstar)));
            }
        }
        Random random = new Random(0x4D33L);
        for (int i = 0; i < list.size(); i += 12) {
            int argb = list.get(i);
            for (float lstar : LSTARS) {
                line("set_luminance", hex(argb), f(lstar), hex(setLuminance(argb, lstar)));
            }
        }
        for (int hue = 0; hue < 360; hue += 30) {
            for (float chroma : GET_CHROMAS) {
                for (float lstar : LSTARS) {
                    float h = hue + random.nextInt(30) + 0.25f * random.nextInt(4);
                    line("get_int", f(h), f(chroma), f(lstar),
                        hex(Cam.Companion.getInt(h, chroma, lstar)));
                }
            }
        }
        double[] hues = {0, 17.5, 45, 90.25, 120, 151.9, 180, 212.5, 240, 270.75, 300, 333.3, 359.999,
            360, 390, 720.5, -30, -400.25, 1e5};
        for (double hue : hues) {
            for (double chroma : SOLVE_CHROMAS) {
                for (double lstar : SOLVE_LSTARS) {
                    line("solve", d(hue), d(chroma), d(lstar),
                        hex(HctSolver.INSTANCE.solveToInt(hue, chroma, lstar)));
                }
            }
        }
        for (double nan : new double[] {Double.NaN}) {
            line("solve", d(nan), d(16), d(50), hex(HctSolver.INSTANCE.solveToInt(nan, 16, 50)));
            line("solve", d(120), d(nan), d(50), hex(HctSolver.INSTANCE.solveToInt(120, nan, 50)));
            line("solve", d(120), d(16), d(nan), hex(HctSolver.INSTANCE.solveToInt(120, 16, nan)));
        }
    }

    /** The statements of the compiled setLuminance, on an Int color. */
    private static int setLuminance(int argb, float newLuminance) {
        if ((newLuminance < 0.0001) | (newLuminance > 99.9999)) {
            return CamUtils.INSTANCE.argbFromLstar((double) newLuminance);
        }
        Cam baseCam = Cam.Companion.fromInt(argb);
        return Cam.Companion.getInt(baseCam.getHue(), baseCam.getChroma(), newLuminance);
    }

    private static Set<Integer> colors() {
        Set<Integer> set = new LinkedHashSet<>();
        int[] grid = {0, 51, 102, 153, 204, 255};
        for (int r : grid) for (int g : grid) for (int b : grid) set.add(rgb(r, g, b));
        int[] edges = {0, 1, 127, 128, 254, 255};
        for (int r : edges) for (int g : edges) for (int b : edges) set.add(rgb(r, g, b));
        for (int i = 0; i < 256; i++) set.add(rgb(i, i, i));
        for (int i = 0; i < 256; i += 5) {
            set.add(rgb(i, 0, 0));
            set.add(rgb(0, i, 0));
            set.add(rgb(0, 0, i));
            set.add(rgb(255, i, 0));
            set.add(rgb(0, 255, i));
            set.add(rgb(i, 0, 255));
        }
        int[] seeds = {0x6750A4, 0x4285F4, 0xEA4335, 0xFBBC05, 0x34A853, 0x7D5260, 0x625B71, 0x1C1B1F,
            0xE6E1E5, 0x79747E, 0xCAC4D0, 0x49454F, 0xFFFBFE, 0x0B57D0, 0x6DD58C, 0xFFB4AB};
        for (int seed : seeds) set.add(0xFF000000 | seed);
        set.add(0x00123456);
        set.add(0x80FEDCBA);
        set.add(0x7F000000);
        Random random = new Random(0x43414DL);
        for (int i = 0; i < 700; i++) set.add(0xFF000000 | random.nextInt(1 << 24));
        for (int i = 0; i < 20; i++) set.add(random.nextInt());
        return set;
    }

    private static int rgb(int r, int g, int b) {
        return 0xFF000000 | r << 16 | g << 8 | b;
    }

    private void frame() {
        Frame frame = Frame.Companion.getDefault();
        float[] d = frame.getRgbD();
        line("frame", f(frame.getN()), f(frame.getAw()), f(frame.getNbb()), f(frame.getNcb()),
            f(frame.getC()), f(frame.getNc()), f(d[0]), f(d[1]), f(d[2]), f(frame.getFl()),
            f(frame.getFlRoot()), f(frame.getZ()));
    }

    private void tables() throws ReflectiveOperationException {
        line("table", "critical_planes", doubles((double[]) field("CRITICAL_PLANES")));
        for (String name : new String[] {"SCALED_DISCOUNT_FROM_LINRGB", "LINRGB_FROM_SCALED_DISCOUNT"}) {
            StringJoiner joined = new StringJoiner(",");
            for (double[] row : (double[][]) field(name)) joined.add(doubles(row));
            line("table", name.toLowerCase(), joined.toString());
        }
    }

    private static Object field(String name) throws ReflectiveOperationException {
        Field field = HctSolver.class.getDeclaredField(name);
        field.setAccessible(true);
        return field.get(HctSolver.INSTANCE);
    }

    private static String doubles(double[] values) {
        StringJoiner joined = new StringJoiner(",");
        for (double value : values) joined.add(d(value));
        return joined.toString();
    }

    private void cam(int argb) {
        Cam cam = Cam.Companion.fromInt(argb);
        line("cam", hex(argb), f(cam.getHue()), f(cam.getChroma()), f(cam.getJ()), f(cam.getM()),
            f(cam.getS()), f(cam.getJstar()), f(cam.getAstar()), f(cam.getBstar()));
    }

    private void xyz(int argb) {
        float[] xyz = CamUtils.INSTANCE.xyzFromInt(argb);
        line("xyz", hex(argb), f(xyz[0]), f(xyz[1]), f(xyz[2]));
    }

    private void line(String... fields) {
        out.append(String.join("\t", fields)).append('\n');
    }

    private static String hex(int value) {
        return String.format("%08x", value);
    }

    private static String f(float value) {
        return String.format("%08x", Float.floatToRawIntBits(value));
    }

    private static String d(double value) {
        return String.format("%016x", Double.doubleToRawLongBits(value));
    }
}
