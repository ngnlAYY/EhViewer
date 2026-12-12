// Offline reference generator; only JDK needed. Never linked into app/tests.
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import java.util.Random;

public class StorageRulesDiffOracle {
    private static String integers(List<Integer> values) { return values.toString(); }
    public static void main(String[] args) {
        var random = new Random(0x4a4e49534f52544cL);
        for (int test = 0; test < 512; test++) {
            int count = random.nextInt(33);
            var times = new ArrayList<Long>();
            for (int i = 0; i < count; i++) {
                times.add(switch (random.nextInt(6)) { case 0 -> Long.MIN_VALUE; case 1 -> Long.MAX_VALUE; case 2 -> 0L; case 3 -> 10L; default -> random.nextLong(); });
            }
            int limit = random.nextInt(40) - 3;
            var order = new ArrayList<Integer>();
            for (int i = 0; i < count; i++) order.add(i);
            order.sort(Comparator.<Integer>comparingLong(times::get).reversed());
            var deletes = new ArrayList<Integer>();
            for (int i = 0; i < count; i++) if (i >= limit) deletes.add(order.get(i));
            System.out.println("{\"operation\":\"cleanup\",\"modified\":" + times + ",\"maxItems\":" + limit + ",\"expected\":" + integers(deletes) + "}");
        }
    }
}
