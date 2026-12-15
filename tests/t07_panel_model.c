#include "../plugins/xfce/src/usage-model.h"
#include "../plugins/xfce/src/ipc-client.h"
#include "../plugins/xfce/src/presentation.h"

#include <glib.h>
#include <glib/gstdio.h>
#include <gio/gunixsocketaddress.h>
#include <json-glib/json-glib.h>
#include <string.h>

static gchar *
read_fixture (const gchar *name)
{
  gchar *path = g_build_filename (QUOTABAR_TEST_ROOT, "tests", "fixtures", "ipc", name, NULL);
  gchar *contents = NULL;

  g_assert_true (g_file_get_contents (path, &contents, NULL, NULL));
  g_free (path);
  return contents;
}

static void
test_snapshot_keeps_real_percentages (void)
{
  gchar *json = read_fixture ("snapshot-success.json");
  GError *error = NULL;
  QuotaUsageSnapshot *snapshot = quota_usage_snapshot_parse (json, &error);
  const QuotaProviderUsage *provider;
  const QuotaUsageWindow *window;
  gdouble percent = -1.0;

  g_assert_no_error (error);
  g_assert_nonnull (snapshot);
  g_assert_cmpuint (quota_usage_snapshot_get_provider_count (snapshot), ==, 1);
  provider = quota_usage_snapshot_get_provider (snapshot, "codex");
  g_assert_nonnull (provider);
  g_assert_cmpstr (quota_provider_usage_get_source (provider), ==, "cli");
  window = quota_provider_usage_get_window (provider, 0);
  g_assert_nonnull (window);
  g_assert_cmpstr (quota_usage_window_get_period (window), ==, "session");
  g_assert_true (quota_usage_window_get_percent (window, FALSE, &percent));
  g_assert_cmpfloat (percent, ==, 42.0);
  g_assert_true (quota_usage_window_get_percent (window, TRUE, &percent));
  g_assert_cmpfloat (percent, ==, 58.0);

  quota_usage_snapshot_free (snapshot);
  g_free (json);
}

static void
test_missing_usage_remains_unavailable (void)
{
  gchar *json = read_fixture ("snapshot-missing-fields.json");
  GError *error = NULL;
  QuotaUsageSnapshot *snapshot = quota_usage_snapshot_parse (json, &error);
  const QuotaProviderUsage *provider;
  const QuotaUsageWindow *window;
  gdouble percent = -1.0;

  g_assert_no_error (error);
  g_assert_nonnull (snapshot);
  provider = quota_usage_snapshot_get_provider (snapshot, "gemini");
  g_assert_nonnull (provider);
  g_assert_cmpstr (quota_provider_usage_get_status (provider), ==, "unavailable");
  window = quota_provider_usage_get_window (provider, 0);
  g_assert_nonnull (window);
  g_assert_false (quota_usage_window_get_percent (window, FALSE, &percent));
  g_assert_false (quota_usage_window_get_percent (window, TRUE, &percent));

  quota_usage_snapshot_free (snapshot);
  g_free (json);
}

static void
test_stale_snapshot_keeps_last_success_and_timestamp (void)
{
  gchar *json = read_fixture ("snapshot-stale.json");
  GError *error = NULL;
  QuotaUsageSnapshot *snapshot = quota_usage_snapshot_parse (json, &error);
  const QuotaProviderUsage *provider;
  const QuotaUsageWindow *window;
  gdouble percent = -1.0;

  g_assert_no_error (error);
  g_assert_nonnull (snapshot);
  g_assert_true (quota_usage_snapshot_is_stale (snapshot));
  provider = quota_usage_snapshot_get_provider (snapshot, "claude");
  g_assert_nonnull (provider);
  g_assert_cmpstr (quota_provider_usage_get_status (provider), ==, "error");
  g_assert_cmpstr (quota_provider_usage_get_updated_at (provider), ==, "2026-12-08T14:00:00Z");
  window = quota_provider_usage_get_window (provider, 0);
  g_assert_true (quota_usage_window_get_percent (window, FALSE, &percent));
  g_assert_cmpfloat (percent, ==, 73.0);

  quota_usage_snapshot_free (snapshot);
  g_free (json);
}

static void
test_invalid_percent_is_rejected (void)
{
  const gchar *json = "{\"version\":1,\"id\":\"x\",\"result\":{\"providers\":[{\"provider\":\"codex\",\"source\":\"cli\",\"status\":\"available\",\"windows\":[{\"id\":\"s\",\"label\":\"Session\",\"period\":\"session\",\"usedPercent\":101,\"remainingPercent\":null}]}]}}";
  GError *error = NULL;
  QuotaUsageSnapshot *snapshot = quota_usage_snapshot_parse (json, &error);

  g_assert_null (snapshot);
  g_assert_error (error, QUOTA_USAGE_MODEL_ERROR, QUOTA_USAGE_MODEL_ERROR_INVALID_DATA);
  g_clear_error (&error);
}

static void
test_equal_snapshots_do_not_require_panel_rebuild (void)
{
  gchar *json = read_fixture ("snapshot-success.json");
  GRegex *percent = g_regex_new ("42\\.0", 0, 0, NULL);
  GRegex *status = g_regex_new ("\"status\":\"available\"", 0, 0, NULL);
  GRegex *result = g_regex_new ("\"result\":\\{", 0, 0, NULL);
  gchar *changed_json = g_regex_replace_literal (percent, json, -1, 0, "43.0", 0, NULL);
  gchar *changed_status_json = g_regex_replace_literal (status, json, -1, 0, "\"status\":\"error\"", 0, NULL);
  gchar *stale_json = g_regex_replace_literal (result, json, -1, 0, "\"result\":{\"stale\":true,", 0, NULL);
  QuotaUsageSnapshot *first = quota_usage_snapshot_parse (json, NULL);
  QuotaUsageSnapshot *same = quota_usage_snapshot_parse (json, NULL);
  QuotaUsageSnapshot *changed = quota_usage_snapshot_parse (changed_json, NULL);
  QuotaUsageSnapshot *changed_status = quota_usage_snapshot_parse (changed_status_json, NULL);
  QuotaUsageSnapshot *stale = quota_usage_snapshot_parse (stale_json, NULL);

  g_assert_nonnull (first);
  g_assert_nonnull (same);
  g_assert_nonnull (changed);
  g_assert_nonnull (changed_status);
  g_assert_nonnull (stale);
  g_assert_true (quota_usage_snapshot_equal (first, same));
  g_assert_false (quota_usage_snapshot_equal (first, changed));
  g_assert_false (quota_usage_snapshot_equal (first, changed_status));
  g_assert_false (quota_usage_snapshot_equal (first, stale));
  g_assert_false (quota_usage_snapshot_equal (first, NULL));

  quota_usage_snapshot_free (first);
  quota_usage_snapshot_free (same);
  quota_usage_snapshot_free (changed);
  quota_usage_snapshot_free (changed_status);
  quota_usage_snapshot_free (stale);
  g_regex_unref (percent);
  g_regex_unref (status);
  g_regex_unref (result);
  g_free (changed_json);
  g_free (changed_status_json);
  g_free (stale_json);
  g_free (json);
}

static void
test_settings_change_detection (void)
{
  const gchar *original = "{\"compact\":true,\"visibleProviders\":[\"codex\",\"claude\"],\"refreshIntervalSeconds\":300}";
  const gchar *reformatted = "{ \"refreshIntervalSeconds\": 300, \"visibleProviders\": [\"codex\", \"claude\"], \"compact\": true }";
  const gchar *different_mode = "{\"compact\":false,\"visibleProviders\":[\"codex\",\"claude\"],\"refreshIntervalSeconds\":300}";
  const gchar *different_order = "{\"compact\":true,\"visibleProviders\":[\"claude\",\"codex\"],\"refreshIntervalSeconds\":300}";

  g_assert_true (quota_panel_settings_equal (original, original));
  g_assert_true (quota_panel_settings_equal (original, reformatted));
  g_assert_false (quota_panel_settings_equal (original, different_mode));
  g_assert_false (quota_panel_settings_equal (original, different_order));
  g_assert_false (quota_panel_settings_equal (NULL, original));
  g_assert_true (quota_panel_settings_equal (NULL, NULL));
}

static void
test_panel_projection_never_draws_missing_usage_as_zero (void)
{
  gchar *json = read_fixture ("snapshot-missing-fields.json");
  GError *error = NULL;
  QuotaUsageSnapshot *snapshot = quota_usage_snapshot_parse (json, &error);
  const QuotaProviderUsage *provider;
  const QuotaUsageWindow *window;
  QuotaPanelWindowDisplay display;

  g_assert_no_error (error);
  provider = quota_usage_snapshot_get_provider (snapshot, "gemini");
  window = quota_provider_usage_get_window (provider, 0);
  quota_panel_window_display_init (&display, window);
  g_assert_cmpstr (display.period_mark, ==, "D");
  g_assert_false (display.show_bar);
  g_assert_cmpstr (display.percent_text, ==, "N/D");
  g_assert_cmpfloat (display.fraction, ==, 0.0);
  quota_panel_window_display_clear (&display);
  quota_usage_snapshot_free (snapshot);
  g_free (json);
}

static void
test_panel_projection_maps_periods_and_usage_colors (void)
{
  g_assert_cmpstr (quota_panel_window_mark ("session", "Session"), ==, "S");
  g_assert_cmpstr (quota_panel_window_mark ("daily", "Daily"), ==, "D");
  g_assert_cmpstr (quota_panel_window_mark ("weekly", "Weekly"), ==, "W");
  g_assert_cmpstr (quota_panel_window_mark ("monthly", "Monthly"), ==, "M");
  g_assert_cmpstr (quota_panel_window_mark ("custom", "Rolling window"), ==, "Rolling window");
  g_assert_cmpstr (quota_panel_usage_color_class (74.99), ==, "usage-low");
  g_assert_cmpstr (quota_panel_usage_color_class (75.0), ==, "usage-medium");
  g_assert_cmpstr (quota_panel_usage_color_class (89.99), ==, "usage-medium");
  g_assert_cmpstr (quota_panel_usage_color_class (90.0), ==, "usage-high");
  g_assert_cmpstr (quota_panel_provider_mark ("codex"), ==, "∞");
  g_assert_cmpstr (quota_panel_provider_mark ("claude"), ==, "✳");
  g_assert_cmpstr (quota_panel_provider_mark ("gemini"), ==, "✦");
}

static void
test_panel_projection_can_show_remaining_without_changing_usage_color (void)
{
  gchar *json = read_fixture ("snapshot-success.json");
  GError *error = NULL;
  QuotaUsageSnapshot *snapshot = quota_usage_snapshot_parse (json, &error);
  const QuotaProviderUsage *provider;
  const QuotaUsageWindow *window;
  QuotaPanelWindowDisplay display;

  g_assert_no_error (error);
  provider = quota_usage_snapshot_get_provider (snapshot, "codex");
  window = quota_provider_usage_get_window (provider, 0);
  quota_panel_window_display_init_for_mode (&display, window, TRUE);
  g_assert_true (display.show_bar);
  g_assert_cmpstr (display.percent_text, ==, "58%");
  g_assert_cmpfloat (display.fraction, ==, 0.58);
  g_assert_cmpstr (display.usage_class, ==, "usage-low");
  quota_panel_window_display_clear (&display);
  quota_usage_snapshot_free (snapshot);
  g_free (json);
}

static void
test_panel_tooltip_contains_provenance_usage_and_reset (void)
{
  gchar *json = read_fixture ("snapshot-stale.json");
  GError *error = NULL;
  QuotaUsageSnapshot *snapshot = quota_usage_snapshot_parse (json, &error);
  const QuotaProviderUsage *provider;
  gchar *tooltip;

  g_assert_no_error (error);
  provider = quota_usage_snapshot_get_provider (snapshot, "claude");
  tooltip = quota_panel_provider_tooltip (provider, TRUE);
  g_assert_nonnull (strstr (tooltip, "cli"));
  g_assert_nonnull (strstr (tooltip, "dados desatualizados"));
  g_assert_nonnull (strstr (tooltip, "Atualizado: 2026-12-08T14:00:00Z"));
  g_assert_nonnull (strstr (tooltip, "73% usado"));
  g_assert_nonnull (strstr (tooltip, "27% restante"));
  g_assert_nonnull (strstr (tooltip, "reset 2026-12-08T20:00:00Z"));
  g_free (tooltip);
  quota_usage_snapshot_free (snapshot);
  g_free (json);
}

static void
test_panel_tooltip_shows_missing_values_without_zero (void)
{
  gchar *json = read_fixture ("snapshot-missing-fields.json");
  GError *error = NULL;
  QuotaUsageSnapshot *snapshot = quota_usage_snapshot_parse (json, &error);
  const QuotaProviderUsage *provider;
  gchar *tooltip;
  gchar *no_provider_tooltip;

  g_assert_no_error (error);
  provider = quota_usage_snapshot_get_provider (snapshot, "gemini");
  tooltip = quota_panel_provider_tooltip (provider, FALSE);
  no_provider_tooltip = quota_panel_provider_tooltip (NULL, FALSE);
  g_assert_nonnull (strstr (tooltip, "cli · indisponível"));
  g_assert_nonnull (strstr (tooltip, "Daily · uso N/D · restante N/D"));
  g_assert_null (strstr (tooltip, "0%"));
  g_assert_nonnull (strstr (no_provider_tooltip, "Sem dados disponíveis · N/D"));

  g_free (tooltip);
  g_free (no_provider_tooltip);
  quota_usage_snapshot_free (snapshot);
  g_free (json);
}

typedef struct
{
  GSocketListener *listener;
} MockDaemon;

typedef struct
{
  GMainLoop *loop;
  gboolean called;
  gboolean success;
  gchar *settings_json;
} SettingsResult;

typedef struct
{
  GMainLoop *loop;
  gboolean called;
  gboolean success;
} IpcResult;

static gpointer
serve_one_snapshot (gpointer user_data)
{
  MockDaemon *daemon = user_data;
  GError *error = NULL;
  GSocketConnection *connection = g_socket_listener_accept (daemon->listener, NULL, NULL, &error);
  g_assert_no_error (error);
  g_assert_nonnull (connection);
  if (connection != NULL)
    {
      GDataInputStream *input = g_data_input_stream_new (g_io_stream_get_input_stream (G_IO_STREAM (connection)));
      gchar *line = g_data_input_stream_read_line (input, NULL, NULL, &error);
      g_assert_no_error (error);
      g_assert_nonnull (line);
      if (line != NULL)
        {
          JsonParser *parser = json_parser_new ();
          gchar *request_id = NULL;
          if (json_parser_load_from_data (parser, line, -1, NULL) &&
              JSON_NODE_HOLDS_OBJECT (json_parser_get_root (parser)))
            {
              JsonObject *request = json_node_get_object (json_parser_get_root (parser));
              JsonNode *id = json_object_get_member (request, "id");
              if (id != NULL && JSON_NODE_HOLDS_VALUE (id) && json_node_get_value_type (id) == G_TYPE_STRING)
                request_id = g_strdup (json_node_get_string (id));
            }
          gchar *response = g_strdup_printf (
            "{\"version\":1,\"id\":\"%s\",\"result\":{\"providers\":[{\"provider\":\"codex\",\"source\":\"cli\",\"status\":\"available\",\"windows\":[{\"id\":\"s\",\"label\":\"Session\",\"period\":\"session\",\"usedPercent\":34,\"remainingPercent\":66}]}]}}\n",
            request_id == NULL ? "invalid" : request_id);
          gsize written = 0;
          g_assert_nonnull (request_id);
          g_output_stream_write_all (g_io_stream_get_output_stream (G_IO_STREAM (connection)), response,
                                     strlen (response), &written, NULL, &error);
          g_assert_no_error (error);
          g_free (request_id);
          g_object_unref (parser);
          g_free (response);
          g_free (line);
        }
      g_object_unref (input);
      g_object_unref (connection);
    }
  return NULL;
}

static gpointer
serve_one_settings (gpointer user_data)
{
  MockDaemon *daemon = user_data;
  GError *error = NULL;
  GSocketConnection *connection = g_socket_listener_accept (daemon->listener, NULL, NULL, &error);
  g_assert_no_error (error);
  g_assert_nonnull (connection);
  if (connection != NULL)
    {
      GDataInputStream *input = g_data_input_stream_new (g_io_stream_get_input_stream (G_IO_STREAM (connection)));
      gchar *line = g_data_input_stream_read_line (input, NULL, NULL, &error);
      JsonParser *parser = json_parser_new ();
      gchar *request_id = NULL;
      gchar *response;
      gsize written = 0;
      g_assert_no_error (error);
      g_assert_nonnull (line);
      if (line != NULL && json_parser_load_from_data (parser, line, -1, NULL) &&
          JSON_NODE_HOLDS_OBJECT (json_parser_get_root (parser)))
        {
          JsonObject *request = json_node_get_object (json_parser_get_root (parser));
          JsonNode *id = json_object_get_member (request, "id");
          JsonNode *method = json_object_get_member (request, "method");
          JsonNode *params = json_object_get_member (request, "params");
          g_assert_cmpstr (json_node_get_string (method), ==, "update_settings");
          g_assert_true (JSON_NODE_HOLDS_OBJECT (params));
          g_assert_true (json_object_get_boolean_member (json_node_get_object (params), "compact"));
          if (id != NULL && JSON_NODE_HOLDS_VALUE (id))
            request_id = g_strdup (json_node_get_string (id));
        }
      response = g_strdup_printf (
        "{\"version\":1,\"id\":\"%s\",\"result\":{\"compact\":true,\"showRemaining\":false,\"visibleProviders\":[\"codex\"],\"providerOrder\":[\"codex\",\"claude\",\"gemini\"],\"visibleWindows\":[],\"selectedModels\":[],\"refreshIntervalSeconds\":300}}\n",
        request_id == NULL ? "invalid" : request_id);
      g_assert_nonnull (request_id);
      g_output_stream_write_all (g_io_stream_get_output_stream (G_IO_STREAM (connection)),
                                 response, strlen (response), &written, NULL, &error);
      g_assert_no_error (error);
      g_free (request_id);
      g_free (response);
      g_clear_pointer (&line, g_free);
      g_object_unref (parser);
      g_object_unref (input);
      g_object_unref (connection);
    }
  return NULL;
}

static void
ipc_snapshot_received (QuotaIpcClient *client, QuotaUsageSnapshot *snapshot,
                       const GError *error, gpointer user_data)
{
  IpcResult *result = user_data;
  (void) client;
  result->called = TRUE;
  result->success = error == NULL && snapshot != NULL &&
                    quota_usage_snapshot_get_provider_count (snapshot) == 1;
  quota_usage_snapshot_free (snapshot);
  g_main_loop_quit (result->loop);
}

static void
ipc_settings_received (QuotaIpcClient *client, const gchar *settings_json,
                       const GError *error, gpointer user_data)
{
  SettingsResult *result = user_data;
  (void) client;
  result->called = TRUE;
  result->success = error == NULL && settings_json != NULL &&
                    strstr (settings_json, "\"compact\":true") != NULL &&
                    strstr (settings_json, "\"refreshIntervalSeconds\":300") != NULL;
  result->settings_json = g_strdup (settings_json);
  g_main_loop_quit (result->loop);
}

static gboolean
quit_test_loop (gpointer user_data)
{
  g_main_loop_quit (user_data);
  return G_SOURCE_REMOVE;
}

static void
test_ipc_snapshot_is_async_and_decoded (void)
{
  GError *error = NULL;
  gchar *directory = g_dir_make_tmp ("quotabar-t07-ipc-XXXXXX", &error);
  gchar *socket_path;
  GSocketListener *listener = g_socket_listener_new ();
  GSocketAddress *address;
  MockDaemon daemon = { listener };
  GThread *server;
  QuotaIpcClient *client;
  IpcResult result = { g_main_loop_new (NULL, FALSE), FALSE, FALSE };

  g_assert_no_error (error);
  g_assert_nonnull (directory);
  socket_path = g_build_filename (directory, "daemon.sock", NULL);
  address = g_unix_socket_address_new (socket_path);
  g_assert_no_error (error);
  gboolean listening = g_socket_listener_add_address (listener, address, G_SOCKET_TYPE_STREAM,
                                                       G_SOCKET_PROTOCOL_DEFAULT, NULL, NULL, &error);
  if (!listening)
    g_test_message ("Mock listener setup failed: %s", error == NULL ? "unknown error" : error->message);
  g_assert_true (listening);
  g_assert_no_error (error);
  server = g_thread_new ("quotabar-test-daemon", serve_one_snapshot, &daemon);
  client = quota_ipc_client_new_for_socket (socket_path);
  quota_ipc_client_request_snapshot (client, ipc_snapshot_received, &result);
  g_assert_false (result.called);
  g_main_loop_run (result.loop);
  g_assert_true (result.called);
  g_assert_true (result.success);

  g_thread_join (server);
  quota_ipc_client_cancel (client);
  g_object_unref (client);
  g_main_loop_unref (result.loop);
  g_socket_listener_close (listener);
  g_object_unref (address);
  g_object_unref (listener);
  g_remove (socket_path);
  g_rmdir (directory);
  g_free (socket_path);
  g_free (directory);
}

static void
test_ipc_settings_patch_is_async_and_decoded (void)
{
  GError *error = NULL;
  gchar *directory = g_dir_make_tmp ("quotabar-t08-settings-XXXXXX", &error);
  gchar *socket_path = g_build_filename (directory, "daemon.sock", NULL);
  GSocketListener *listener = g_socket_listener_new ();
  GSocketAddress *address = g_unix_socket_address_new (socket_path);
  MockDaemon daemon = { listener };
  GThread *server;
  QuotaIpcClient *client;
  SettingsResult result = { g_main_loop_new (NULL, FALSE), FALSE, FALSE, NULL };

  g_assert_no_error (error);
  g_assert_true (g_socket_listener_add_address (listener, address, G_SOCKET_TYPE_STREAM,
                                                G_SOCKET_PROTOCOL_DEFAULT, NULL, NULL, &error));
  g_assert_no_error (error);
  server = g_thread_new ("quotabar-settings-daemon", serve_one_settings, &daemon);
  client = quota_ipc_client_new_for_socket (socket_path);
  quota_ipc_client_update_settings (client, "{\"compact\":true}", ipc_settings_received, &result);
  g_assert_false (result.called);
  g_main_loop_run (result.loop);
  g_assert_true (result.called);
  g_assert_true (result.success);
  g_assert_nonnull (strstr (result.settings_json, "\"visibleWindows\":[]"));

  g_thread_join (server);
  quota_ipc_client_cancel (client);
  g_object_unref (client);
  g_main_loop_unref (result.loop);
  g_socket_listener_close (listener);
  g_object_unref (address);
  g_object_unref (listener);
  g_remove (socket_path);
  g_rmdir (directory);
  g_free (result.settings_json);
  g_free (socket_path);
  g_free (directory);
}

static void
test_ipc_cancel_suppresses_callback (void)
{
  GError *error = NULL;
  gchar *directory = g_dir_make_tmp ("quotabar-t07-cancel-XXXXXX", &error);
  gchar *socket_path = g_build_filename (directory, "missing.sock", NULL);
  QuotaIpcClient *client = quota_ipc_client_new_for_socket (socket_path);
  IpcResult result = { g_main_loop_new (NULL, FALSE), FALSE, FALSE };

  g_assert_no_error (error);
  quota_ipc_client_request_snapshot (client, ipc_snapshot_received, &result);
  quota_ipc_client_request_refresh (client, ipc_snapshot_received, &result);
  quota_ipc_client_cancel (client);
  g_timeout_add (50, quit_test_loop, result.loop);
  g_main_loop_run (result.loop);
  g_assert_false (result.called);

  g_object_unref (client);
  g_main_loop_unref (result.loop);
  g_rmdir (directory);
  g_free (socket_path);
  g_free (directory);
}

static void
test_ipc_client_recovers_after_daemon_returns (void)
{
  GError *error = NULL;
  gchar *directory = g_dir_make_tmp ("quotabar-t07-reconnect-XXXXXX", &error);
  gchar *socket_path = g_build_filename (directory, "daemon.sock", NULL);
  GSocketListener *listener = NULL;
  GSocketAddress *address = NULL;
  MockDaemon daemon;
  GThread *server;
  QuotaIpcClient *client = quota_ipc_client_new_for_socket (socket_path);
  IpcResult result = { g_main_loop_new (NULL, FALSE), FALSE, FALSE };

  g_assert_no_error (error);
  quota_ipc_client_request_snapshot (client, ipc_snapshot_received, &result);
  g_main_loop_run (result.loop);
  g_assert_true (result.called);
  g_assert_false (result.success);

  result.called = FALSE;
  result.success = FALSE;
  listener = g_socket_listener_new ();
  daemon.listener = listener;
  address = g_unix_socket_address_new (socket_path);
  g_assert_true (g_socket_listener_add_address (listener, address, G_SOCKET_TYPE_STREAM,
                                                G_SOCKET_PROTOCOL_DEFAULT, NULL, NULL, &error));
  g_assert_no_error (error);
  server = g_thread_new ("quotabar-restarted-daemon", serve_one_snapshot, &daemon);
  quota_ipc_client_request_snapshot (client, ipc_snapshot_received, &result);
  g_main_loop_run (result.loop);
  g_assert_true (result.called);
  g_assert_true (result.success);

  g_thread_join (server);
  quota_ipc_client_cancel (client);
  g_object_unref (client);
  g_main_loop_unref (result.loop);
  g_socket_listener_close (listener);
  g_object_unref (address);
  g_object_unref (listener);
  g_remove (socket_path);
  g_rmdir (directory);
  g_free (socket_path);
  g_free (directory);
}

typedef struct
{
  GSocketListener *listener;
  GCancellable *cancellable;
  GMainLoop *loop;
  QuotaIpcClient *client;
  GMutex mutex;
  GCond cond;
  gboolean release_snapshot;
  gboolean saw_refresh;
  gboolean refresh_called;
  gboolean refresh_succeeded;
  gboolean timed_out;
} QueuedRefreshTest;

static void
queued_snapshot_received (QuotaIpcClient *client, QuotaUsageSnapshot *snapshot,
                          const GError *error, gpointer user_data)
{
  (void) client;
  (void) error;
  (void) user_data;
  quota_usage_snapshot_free (snapshot);
}

static void
queued_refresh_received (QuotaIpcClient *client, QuotaUsageSnapshot *snapshot,
                         const GError *error, gpointer user_data)
{
  QueuedRefreshTest *test = user_data;
  (void) client;
  quota_usage_snapshot_free (snapshot);
  test->refresh_called = TRUE;
  test->refresh_succeeded = error == NULL;
  if (test->refresh_succeeded)
    g_main_loop_quit (test->loop);
}

static gboolean
click_refresh_while_snapshot_is_held (gpointer user_data)
{
  QueuedRefreshTest *test = user_data;
  quota_ipc_client_request_refresh (test->client, queued_refresh_received, test);
  g_mutex_lock (&test->mutex);
  test->release_snapshot = TRUE;
  g_cond_signal (&test->cond);
  g_mutex_unlock (&test->mutex);
  return G_SOURCE_REMOVE;
}

static gpointer
serve_held_snapshot_then_refresh (gpointer user_data)
{
  QueuedRefreshTest *test = user_data;
  GError *error = NULL;
  GSocketConnection *connection = g_socket_listener_accept (test->listener, NULL,
                                                              test->cancellable, &error);
  g_assert_no_error (error);
  g_assert_nonnull (connection);
  GDataInputStream *input = g_data_input_stream_new (g_io_stream_get_input_stream (G_IO_STREAM (connection)));
  gchar *line = g_data_input_stream_read_line (input, NULL, NULL, &error);
  g_assert_no_error (error);
  g_assert_nonnull (line);
  JsonParser *parser = json_parser_new ();
  g_assert_true (json_parser_load_from_data (parser, line, -1, &error));
  g_assert_no_error (error);
  JsonObject *request = json_node_get_object (json_parser_get_root (parser));
  g_assert_cmpstr (json_object_get_string_member (request, "method"), ==, "get_snapshot");
  gchar *id = g_strdup (json_object_get_string_member (request, "id"));

  g_main_context_invoke (NULL, click_refresh_while_snapshot_is_held, test);
  g_mutex_lock (&test->mutex);
  while (!test->release_snapshot)
    g_cond_wait (&test->cond, &test->mutex);
  g_mutex_unlock (&test->mutex);

  gchar *response = g_strdup_printf ("{\"version\":1,\"id\":\"%s\",\"result\":{\"providers\":[]}}\n", id);
  gsize written = 0;
  g_assert_true (g_output_stream_write_all (g_io_stream_get_output_stream (G_IO_STREAM (connection)),
                                            response, strlen (response), &written, NULL, &error));
  g_assert_no_error (error);
  g_free (response);
  g_free (id);
  g_free (line);
  g_object_unref (parser);
  g_object_unref (input);
  g_object_unref (connection);

  connection = g_socket_listener_accept (test->listener, NULL, test->cancellable, &error);
  if (connection == NULL)
    {
      g_clear_error (&error);
      return NULL;
    }
  input = g_data_input_stream_new (g_io_stream_get_input_stream (G_IO_STREAM (connection)));
  line = g_data_input_stream_read_line (input, NULL, NULL, &error);
  g_assert_no_error (error);
  g_assert_nonnull (line);
  parser = json_parser_new ();
  g_assert_true (json_parser_load_from_data (parser, line, -1, &error));
  g_assert_no_error (error);
  request = json_node_get_object (json_parser_get_root (parser));
  test->saw_refresh = g_strcmp0 (json_object_get_string_member (request, "method"), "refresh") == 0;
  id = g_strdup (json_object_get_string_member (request, "id"));
  response = g_strdup_printf ("{\"version\":1,\"id\":\"%s\",\"result\":{}}\n", id);
  g_assert_true (g_output_stream_write_all (g_io_stream_get_output_stream (G_IO_STREAM (connection)),
                                            response, strlen (response), &written, NULL, &error));
  g_assert_no_error (error);
  g_free (response);
  g_free (id);
  g_free (line);
  g_object_unref (parser);
  g_object_unref (input);
  g_object_unref (connection);
  return NULL;
}

static gboolean
queued_refresh_timeout (gpointer user_data)
{
  QueuedRefreshTest *test = user_data;
  test->timed_out = TRUE;
  g_cancellable_cancel (test->cancellable);
  g_main_loop_quit (test->loop);
  return G_SOURCE_REMOVE;
}

static void
test_ipc_refresh_waits_for_automatic_snapshot (void)
{
  GError *error = NULL;
  gchar *directory = g_dir_make_tmp ("quotabar-refresh-XXXXXX", &error);
  gchar *socket_path = g_build_filename (directory, "daemon.sock", NULL);
  GSocketAddress *address = g_unix_socket_address_new (socket_path);
  QueuedRefreshTest test = { 0 };
  g_assert_no_error (error);
  test.listener = g_socket_listener_new ();
  test.cancellable = g_cancellable_new ();
  test.loop = g_main_loop_new (NULL, FALSE);
  g_mutex_init (&test.mutex);
  g_cond_init (&test.cond);
  gboolean listening = g_socket_listener_add_address (test.listener, address, G_SOCKET_TYPE_STREAM,
                                                       G_SOCKET_PROTOCOL_DEFAULT, NULL, NULL, &error);
  if (!listening)
    g_test_message ("Mock listener setup failed: %s", error == NULL ? "unknown error" : error->message);
  g_assert_true (listening);
  g_assert_no_error (error);
  test.client = quota_ipc_client_new_for_socket (socket_path);
  GThread *server = g_thread_new ("held-snapshot-daemon", serve_held_snapshot_then_refresh, &test);
  quota_ipc_client_request_snapshot (test.client, queued_snapshot_received, &test);
  guint timeout = g_timeout_add_seconds (7, queued_refresh_timeout, &test);
  g_main_loop_run (test.loop);
  if (!test.timed_out)
    g_source_remove (timeout);
  g_thread_join (server);
  g_assert_false (test.timed_out);
  g_assert_true (test.saw_refresh);
  g_assert_true (test.refresh_called);
  g_assert_true (test.refresh_succeeded);
  quota_ipc_client_cancel (test.client);
  g_object_unref (test.client);
  g_cond_clear (&test.cond);
  g_mutex_clear (&test.mutex);
  g_main_loop_unref (test.loop);
  g_object_unref (test.cancellable);
  g_socket_listener_close (test.listener);
  g_object_unref (test.listener);
  g_object_unref (address);
  g_remove (socket_path);
  g_rmdir (directory);
  g_free (socket_path);
  g_free (directory);
}

int
main (int argc, char **argv)
{
  g_test_init (&argc, &argv, NULL);
  g_test_add_func ("/quotabar/panel/model/real-percentages", test_snapshot_keeps_real_percentages);
  g_test_add_func ("/quotabar/panel/model/missing-is-not-zero", test_missing_usage_remains_unavailable);
  g_test_add_func ("/quotabar/panel/model/stale-preserves-data", test_stale_snapshot_keeps_last_success_and_timestamp);
  g_test_add_func ("/quotabar/panel/model/rejects-invalid-percent", test_invalid_percent_is_rejected);
  g_test_add_func ("/quotabar/panel/model/equal-snapshots", test_equal_snapshots_do_not_require_panel_rebuild);
  g_test_add_func ("/quotabar/panel/model/settings-change-detection", test_settings_change_detection);
  g_test_add_func ("/quotabar/panel/presentation/missing-is-not-zero", test_panel_projection_never_draws_missing_usage_as_zero);
  g_test_add_func ("/quotabar/panel/presentation/periods-and-colors", test_panel_projection_maps_periods_and_usage_colors);
  g_test_add_func ("/quotabar/panel/presentation/remaining-mode", test_panel_projection_can_show_remaining_without_changing_usage_color);
  g_test_add_func ("/quotabar/panel/presentation/tooltip-content", test_panel_tooltip_contains_provenance_usage_and_reset);
  g_test_add_func ("/quotabar/panel/presentation/tooltip-missing-values", test_panel_tooltip_shows_missing_values_without_zero);
  g_test_add_func ("/quotabar/panel/ipc/async-snapshot", test_ipc_snapshot_is_async_and_decoded);
  g_test_add_func ("/quotabar/panel/ipc/settings-patch", test_ipc_settings_patch_is_async_and_decoded);
  g_test_add_func ("/quotabar/panel/ipc/cancel-suppresses-callback", test_ipc_cancel_suppresses_callback);
  g_test_add_func ("/quotabar/panel/ipc/reconnect-after-daemon-returns", test_ipc_client_recovers_after_daemon_returns);
  g_test_add_func ("/quotabar/panel/ipc/refresh-waits-for-snapshot", test_ipc_refresh_waits_for_automatic_snapshot);
  return g_test_run ();
}
