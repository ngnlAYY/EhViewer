import androidx.paging.PagingConfig;
import androidx.paging.PagingSource;
import androidx.paging.PagingState;
import androidx.room.RoomRawQuery;
import androidx.room.paging.util.RoomPagingUtil;
import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import kotlin.coroutines.Continuation;
import kotlin.coroutines.CoroutineContext;
import kotlin.coroutines.EmptyCoroutineContext;
import kotlin.coroutines.intrinsics.IntrinsicsKt;
import kotlin.jvm.functions.Function3;

/**
 * room-paging lane oracle: runs the pinned room-paging 2.8.4 RoomPagingUtil on
 * synthetic loads. Input lines (stdin) and output lines (stdout):
 *
 * <pre>
 * L kind key loadSize itemCount total -> limit offset size prevKey nextKey itemsBefore itemsAfter | error
 * K anchor initialLoadSize            -> refreshKey | config
 * </pre>
 *
 * kind is R, P or A; "-" is null. convertRows answers like SQLite would for a
 * source of {@code total} rows: a negative LIMIT is unbounded and a negative
 * OFFSET is zero. "error" is the IllegalArgumentException LoadResult.Page throws
 * (Room's load turns it into LoadResult.Error); "config" is a PagingConfig the
 * Paging library rejects. Anything else fails the run.
 */
public final class Oracle {
  static final String SOURCE = "SELECT id FROM source_rows WHERE id < ? ORDER BY id";
  static final String PREFIX = "SELECT * FROM ( " + SOURCE + " ) LIMIT ";

  private Oracle() {}

  static Integer key(String text) {
    return text.equals("-") ? null : Integer.valueOf(text);
  }

  static String text(Integer value) {
    return value == null ? "-" : value.toString();
  }

  static PagingSource.LoadParams<Integer> params(String kind, Integer key, int loadSize) {
    switch (kind) {
      case "R":
        return new PagingSource.LoadParams.Refresh<>(key, loadSize, false);
      case "P":
        return new PagingSource.LoadParams.Prepend<>(key, loadSize, false);
      case "A":
        return new PagingSource.LoadParams.Append<>(key, loadSize, false);
      default:
        throw new IllegalStateException("unknown load kind");
    }
  }

  @SuppressWarnings({"unchecked", "rawtypes"})
  static String load(String[] field) {
    Integer key = key(field[2]);
    int loadSize = Integer.parseInt(field[3]);
    int itemCount = Integer.parseInt(field[4]);
    int total = Integer.parseInt(field[5]);
    long[] window = new long[2];
    Function3 convertRows =
        (query, count, continuation) -> {
          String sql = ((RoomRawQuery) query).getSql();
          if (!sql.startsWith(PREFIX)) {
            throw new IllegalStateException("page SQL shape changed");
          }
          String[] parts = sql.substring(PREFIX.length()).split(" OFFSET ", -1);
          if (parts.length != 2) {
            throw new IllegalStateException("page SQL shape changed");
          }
          window[0] = Integer.parseInt(parts[0]);
          window[1] = Integer.parseInt(parts[1]);
          long start = Math.max(0, window[1]);
          long available = Math.max(0, total - start);
          long size = window[0] < 0 ? available : Math.min(window[0], available);
          List<Integer> rows = new ArrayList<>();
          for (long index = 0; index < size; index++) {
            rows.add((int) (start + index));
          }
          return rows;
        };
    Continuation<Object> completion =
        new Continuation<>() {
          @Override
          public CoroutineContext getContext() {
            return EmptyCoroutineContext.INSTANCE;
          }

          @Override
          public void resumeWith(Object result) {
            throw new IllegalStateException("convertRows never suspends");
          }
        };
    Object result;
    try {
      result =
          RoomPagingUtil.queryDatabase(
              params(field[1], key, loadSize),
              new RoomRawQuery(SOURCE),
              itemCount,
              convertRows,
              (Continuation) completion);
    } catch (IllegalArgumentException rejected) {
      return "error";
    }
    if (result == IntrinsicsKt.getCOROUTINE_SUSPENDED()) {
      throw new IllegalStateException("queryDatabase suspended");
    }
    PagingSource.LoadResult.Page<Integer, Integer> page =
        (PagingSource.LoadResult.Page<Integer, Integer>) result;
    return window[0]
        + " "
        + window[1]
        + " "
        + page.getData().size()
        + " "
        + text(page.getPrevKey())
        + " "
        + text(page.getNextKey())
        + " "
        + page.getItemsBefore()
        + " "
        + page.getItemsAfter();
  }

  static String refreshKey(String[] field) {
    PagingConfig config;
    try {
      config = new PagingConfig(1, 1, true, Integer.parseInt(field[2]));
    } catch (IllegalArgumentException rejected) {
      return "config";
    }
    PagingState<Integer, Integer> state =
        new PagingState<>(new ArrayList<>(), key(field[1]), config, 0);
    return text(RoomPagingUtil.getClippedRefreshKey(state));
  }

  public static void main(String[] arguments) throws Exception {
    BufferedReader input =
        new BufferedReader(new InputStreamReader(System.in, StandardCharsets.UTF_8));
    StringBuilder output = new StringBuilder();
    for (String line = input.readLine(); line != null; line = input.readLine()) {
      String[] field = line.split(" ", -1);
      switch (field[0]) {
        case "L":
          output.append(load(field));
          break;
        case "K":
          output.append(refreshKey(field));
          break;
        default:
          throw new IllegalStateException("unknown case kind");
      }
      output.append('\n');
    }
    System.out.print(output);
  }
}
