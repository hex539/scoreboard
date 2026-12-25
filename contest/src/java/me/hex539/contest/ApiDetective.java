package me.hex539.contest;

import java.io.IOException;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.Optional;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CompletionException;
import java.util.concurrent.TimeUnit;
import java.util.function.Supplier;
import java.util.stream.Collectors;
import java.util.stream.Stream;
import javax.annotation.Nullable;
import me.hex539.contest.ContestConfig;
import okhttp3.Credentials;
import okhttp3.OkHttpClient;
import okhttp3.Response;
import okhttp3.Request;

/**
 * Detector for different paths and API versions of a contest on a given server.
 * <p>
 * TODO: fill in the best-matching contest ID and Name fields at the same time
 *       as spidering for the contest.
 */
public final class ApiDetective {
  private ApiDetective() {}

  private static final String[] DOMJUDGE_BASES = {"", "/domjudge"};
  private static final String[] APIV3_BASES = {"", "/api", "/api/v3"};
  private static final String[] CLICS_BASES = {"", "/api", "/api/clics", "/clics-api"};

  public static Optional<ContestConfig.Source> detectApi(String baseUrl) {
    return detectApi(baseUrl, null, null);
  }

  public static Optional<ContestConfig.Source> detectApi(
      String baseUrl,
      @Nullable String username,
      @Nullable String password) {
    return detectAllApis(baseUrl.replaceAll("/+$", ""), username, password)
        .reduce((a,b) -> compare(a,b) > 0 ? a : b);
  }

  private static Stream<ContestConfig.Source> detectAllApis(
      String baseUrl,
      @Nullable String username,
      @Nullable String password) {
    List<CompletableFuture<ProbeResult>> attempts = new ArrayList<>();

    final OkHttpClient client = new OkHttpClient.Builder()
      .connectTimeout(10, TimeUnit.SECONDS)
      .readTimeout(10, TimeUnit.SECONDS)
      .followSslRedirects(true)
      .followRedirects(false)
      .build();

    final Supplier<Request.Builder> requestBuilder = () -> (username != null || password != null)
        ? new Request.Builder().header("Authorization", Credentials.basic(username, password))
        : new Request.Builder();

    try {
      for (String domjudge: DOMJUDGE_BASES) {
        for (String api : APIV3_BASES) {
          final String path = domjudge + api;
          attempts.add(probeAsync(path + "/categories",
              () -> canaryApiV3(client, requestBuilder, baseUrl + path)));
        }
        for (String api : CLICS_BASES) {
          final String path = domjudge + api;
          attempts.add(probeAsync(path + "/contests",
              () -> canaryClics(client, requestBuilder, baseUrl + path)));
        }
      }

      List<ProbeResult> probes = attempts.stream()
          .map(CompletableFuture::join)
          .collect(Collectors.toList());
      List<ContestConfig.Source> results = probes.stream()
          .map(p -> p.source)
          .filter(Objects::nonNull)
          .collect(Collectors.toList());

      if (results.isEmpty()) {
        logProbeFailures(baseUrl, username != null || password != null, probes);
      }
      return results.stream();
    } finally {
      client.dispatcher().executorService().shutdown();
      client.connectionPool().evictAll();
    }
  }

  private static CompletableFuture<ProbeResult> probeAsync(
      String path, Supplier<ContestConfig.Source> probe) {
    return CompletableFuture.supplyAsync(probe)
        .handle((source, error) -> new ProbeResult(path, source, unwrap(error)));
  }

  private static Throwable unwrap(@Nullable Throwable error) {
    return (error instanceof CompletionException && error.getCause() != null)
        ? error.getCause()
        : error;
  }

  private static void logProbeFailures(
      String baseUrl, boolean hasCredentials, List<ProbeResult> probes) {
    List<ProbeResult> failures = probes.stream()
        .filter(p -> p.error != null)
        .collect(Collectors.toList());
    if (failures.isEmpty()) {
      return;
    }

    System.err.println("Probe failures for " + baseUrl + ":");
    failures.stream()
        .collect(Collectors.groupingBy(
            ProbeResult::reason,
            LinkedHashMap::new,
            Collectors.mapping(p -> p.path, Collectors.toList())))
        .entrySet().stream()
        .sorted(Comparator.comparing(e -> "HTTP 404".equals(e.getKey())))
        .map(e -> "  " + e.getKey() + ": "
            + (e.getValue().size() <= 3
                ? String.join(", ", e.getValue())
                : e.getValue().size() + " endpoints"))
        .forEach(System.err::println);

    if (failures.stream().anyMatch(ProbeResult::isAuthError)) {
      System.err.println(hasCredentials
          ? "Authentication failed; check --username and --password."
          : "Authentication required; try passing --username and --password.");
    } else if (failures.stream().allMatch(ProbeResult::isClientError)) {
      System.err.println(hasCredentials
          ? "No API found; check the URL, --username, and --password."
          : "No public API found; try passing --username and --password.");
    }
  }

  private static ContestConfig.Source canaryApiV3(
      final OkHttpClient client,
      final Supplier<Request.Builder> requestBuilder,
      final String baseUrl) throws CompletionException {
    final String url = baseUrl + "/categories";
    try (Response response = client.newCall(requestBuilder.get().url(url).build()).execute()) {
      if (response.code() == 200 && !response.isRedirect()) {
        System.err.println("Hit " + url);
        return ContestConfig.Source.newBuilder()
            .setBaseUrl(baseUrl)
            .setDomjudge3Api(ContestConfig.Domjudge3Api.newBuilder())
            .build();
      }
      throw new HttpStatusException(response.code());
    } catch (IOException e) {
      throw new CompletionException(e);
    }
  }

  private static ContestConfig.Source canaryClics(
      final OkHttpClient client,
      final Supplier<Request.Builder> requestBuilder,
      final String baseUrl) throws CompletionException {
      return canaryClics(client, requestBuilder, baseUrl, false);
  }

  private static ContestConfig.Source canaryClics(
      final OkHttpClient client,
      final Supplier<Request.Builder> requestBuilder,
      final String baseUrl,
      final boolean trailingSlash) throws CompletionException {
    final String url = baseUrl + "/contests" + (trailingSlash ? "/" : "");
    final String gps = baseUrl + "/groups" + (trailingSlash ? "/" : "");
    try (Response response = client.newCall(requestBuilder.get().url(url).build()).execute()) {
      if (response.code() == 308 && response.isRedirect()) {
        if ((url + "/").equals(response.header("Location"))) {
          return canaryClics(client, requestBuilder, baseUrl, true);
        }
      }
      if (response.code() == 200 && !response.isRedirect()) {
        // Check that contests is an array, not a map or HTML page.
        if (!response.body().string().trim().startsWith("[")) {
          return null;
        }
        System.err.println("Hit " + url);

        // If there is an /api/groups endpoint, we're probably using an old
        // version of DOMjudge with endpoints in the wrong place.
        boolean apiInRoot = false;
        try (Response rCanary = client.newCall(requestBuilder.get().url(gps).build()).execute()) {
          apiInRoot = (rCanary.code() == 200 && !rCanary.isRedirect());
        }

        return ContestConfig.Source.newBuilder()
            .setBaseUrl(baseUrl)
            .setClicsApi(ContestConfig.ClicsApi.newBuilder()
                .setApiInRoot(apiInRoot)
                .build())
            .build();
      }
      throw new HttpStatusException(response.code());
    } catch (IOException e) {
      throw new CompletionException(e);
    }
  }

  private static int compare(ContestConfig.Source a, ContestConfig.Source b) {
    if (a.hasClicsApi() != b.hasClicsApi()) {
      return Boolean.compare(a.hasClicsApi(), b.hasClicsApi());
    }
    if (a.hasClicsApi()) {
      return Boolean.compare(!a.getClicsApi().getApiInRoot(), !b.getClicsApi().getApiInRoot());
    }
    return 0;
  }

  private static final class ProbeResult {
    final String path;
    @Nullable final ContestConfig.Source source;
    @Nullable final Throwable error;

    ProbeResult(String path, @Nullable ContestConfig.Source source, @Nullable Throwable error) {
      this.path = path;
      this.source = source;
      this.error = error;
    }

    Optional<Integer> httpCode() {
      return error instanceof HttpStatusException
          ? Optional.of(((HttpStatusException) error).code)
          : Optional.empty();
    }

    boolean isAuthError() {
      return httpCode().filter(c -> c == 401 || c == 403 || c == 407).isPresent();
    }

    boolean isClientError() {
      return httpCode().filter(c -> c >= 400 && c < 500).isPresent();
    }

    String reason() {
      if (error instanceof HttpStatusException) {
        return error.getMessage();
      }
      return error.getClass().getSimpleName()
          + (error.getMessage() != null ? ": " + error.getMessage() : "");
    }
  }

  private static final class HttpStatusException extends IOException {
    final int code;

    HttpStatusException(int code) {
      super("HTTP " + code);
      this.code = code;
    }
  }
}
