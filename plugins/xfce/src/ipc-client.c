#include "ipc-client.h"

#include <gio/gunixsocketaddress.h>
#include <json-glib/json-glib.h>
#include <string.h>

#define QUOTA_IPC_MAX_MESSAGE_BYTES 65536

typedef struct
{
  QuotaIpcClient *client;
  gchar *method;
  gchar *params_json;
  gchar *request_id;
  gchar *request_line;
  GSocketConnection *connection;
  GByteArray *response;
  QuotaIpcCallback callback;
  QuotaIpcSettingsCallback settings_callback;
  gpointer user_data;
  guint timeout_source;
} QuotaIpcRequest;

typedef struct
{
  GObjectClass parent_class;
} QuotaIpcClientClass;

struct _QuotaIpcClient
{
  GObject parent_instance;
  gchar *socket_path;
  guint64 sequence;
  gboolean in_flight;
  GCancellable *cancellable;
  QuotaIpcRequest *active_request;
  QuotaIpcCallback queued_refresh_callback;
  gpointer queued_refresh_user_data;
};

G_DEFINE_TYPE (QuotaIpcClient, quota_ipc_client, G_TYPE_OBJECT)

static void quota_ipc_client_start (QuotaIpcClient *client, const gchar *method,
                                    const gchar *params_json, QuotaIpcCallback callback,
                                    QuotaIpcSettingsCallback settings_callback, gpointer user_data);

static gboolean
quota_ipc_request_timeout (gpointer user_data)
{
  QuotaIpcRequest *request = user_data;
  request->timeout_source = 0;
  g_cancellable_cancel (request->client->cancellable);
  return G_SOURCE_REMOVE;
}

static void
quota_ipc_request_free (QuotaIpcRequest *request)
{
  g_clear_pointer (&request->response, g_byte_array_unref);
  g_clear_object (&request->connection);
  g_clear_object (&request->client);
  g_free (request->method);
  g_free (request->params_json);
  g_free (request->request_id);
  g_free (request->request_line);
  g_free (request);
}

static void
quota_ipc_client_finalize (GObject *object)
{
  QuotaIpcClient *client = QUOTA_IPC_CLIENT (object);
  g_free (client->socket_path);
  g_clear_object (&client->cancellable);
  G_OBJECT_CLASS (quota_ipc_client_parent_class)->finalize (object);
}

static void
quota_ipc_client_class_init (QuotaIpcClientClass *klass)
{
  G_OBJECT_CLASS (klass)->finalize = quota_ipc_client_finalize;
}

static void
quota_ipc_client_init (QuotaIpcClient *client)
{
  const gchar *runtime_dir = g_get_user_runtime_dir ();
  client->socket_path = g_build_filename (runtime_dir, "quotabar", "daemon.sock", NULL);
  client->cancellable = g_cancellable_new ();
}

QuotaIpcClient *
quota_ipc_client_new (void)
{
  QuotaIpcClient *client = g_object_new (QUOTA_TYPE_IPC_CLIENT, NULL);
  return client;
}

QuotaIpcClient *
quota_ipc_client_new_for_socket (const gchar *socket_path)
{
  QuotaIpcClient *client;
  g_return_val_if_fail (socket_path != NULL && socket_path[0] != '\0', NULL);
  client = g_object_new (QUOTA_TYPE_IPC_CLIENT, NULL);
  g_free (client->socket_path);
  client->socket_path = g_strdup (socket_path);
  return client;
}

static void
quota_ipc_request_finish (QuotaIpcRequest *request, QuotaUsageSnapshot *snapshot, GError *error)
{
  QuotaIpcClient *client = request->client;
  if (request->timeout_source != 0)
    g_source_remove (request->timeout_source);
  if (client->active_request == request)
    {
      client->active_request = NULL;
      client->in_flight = FALSE;
      if (client->queued_refresh_callback != NULL)
        {
          QuotaIpcCallback callback = client->queued_refresh_callback;
          gpointer user_data = client->queued_refresh_user_data;
          client->queued_refresh_callback = NULL;
          client->queued_refresh_user_data = NULL;
          quota_ipc_client_start (client, "refresh", "{}", callback, NULL, user_data);
        }
    }
  if (request->callback != NULL)
    request->callback (client, snapshot, error, request->user_data);
  else if (request->settings_callback != NULL)
    request->settings_callback (client, NULL, error, request->user_data);
  else
    quota_usage_snapshot_free (snapshot);
  g_clear_error (&error);
  quota_ipc_request_free (request);
}

static gboolean
quota_ipc_response_is_valid (QuotaIpcRequest *request, const gchar *line, GError **error)
{
  JsonParser *parser = json_parser_new ();
  JsonNode *root;
  JsonObject *object;
  JsonNode *version;
  JsonNode *id;
  gboolean valid = FALSE;

  if (!json_parser_load_from_data (parser, line, -1, error))
    {
      g_object_unref (parser);
      return FALSE;
    }
  root = json_parser_get_root (parser);
  if (!JSON_NODE_HOLDS_OBJECT (root))
    goto invalid;
  object = json_node_get_object (root);
  version = json_object_get_member (object, "version");
  id = json_object_get_member (object, "id");
  if (version == NULL || !JSON_NODE_HOLDS_VALUE (version) ||
      json_node_get_value_type (version) != G_TYPE_INT64 || json_node_get_int (version) != 1 ||
      id == NULL || !JSON_NODE_HOLDS_VALUE (id) || json_node_get_value_type (id) != G_TYPE_STRING ||
      g_strcmp0 (json_node_get_string (id), request->request_id) != 0)
    goto invalid;
  if (json_object_has_member (object, "error"))
    {
      JsonNode *error_node = json_object_get_member (object, "error");
      if (!JSON_NODE_HOLDS_OBJECT (error_node) || json_object_has_member (object, "result"))
        goto invalid;
      g_set_error_literal (error, G_IO_ERROR, G_IO_ERROR_FAILED, "QuotaBar daemon rejected the request");
      goto out;
    }
  if (!json_object_has_member (object, "result") || !JSON_NODE_HOLDS_OBJECT (json_object_get_member (object, "result")))
    goto invalid;
  valid = TRUE;
  goto out;

invalid:
  g_set_error_literal (error, G_IO_ERROR, G_IO_ERROR_INVALID_DATA, "QuotaBar daemon returned an invalid response");
out:
  g_object_unref (parser);
  return valid;
}

static gchar *
quota_ipc_response_result_json (const gchar *line, GError **error)
{
  JsonParser *parser = json_parser_new ();
  JsonGenerator *generator = json_generator_new ();
  JsonNode *root;
  JsonObject *envelope;
  JsonNode *result;
  gchar *json = NULL;

  if (!json_parser_load_from_data (parser, line, -1, error))
    goto out;
  root = json_parser_get_root (parser);
  if (!JSON_NODE_HOLDS_OBJECT (root))
    goto invalid;
  envelope = json_node_get_object (root);
  result = json_object_get_member (envelope, "result");
  if (result == NULL || !JSON_NODE_HOLDS_OBJECT (result))
    goto invalid;
  json_generator_set_root (generator, result);
  json = json_generator_to_data (generator, NULL);
  goto out;

invalid:
  g_set_error_literal (error, G_IO_ERROR, G_IO_ERROR_INVALID_DATA,
                       "QuotaBar daemon returned invalid settings");
out:
  g_object_unref (generator);
  g_object_unref (parser);
  return json;
}

static void
quota_ipc_read_next (QuotaIpcRequest *request);

static void
quota_ipc_read_done (GObject *source, GAsyncResult *result, gpointer user_data)
{
  QuotaIpcRequest *request = user_data;
  GError *error = NULL;
  GBytes *bytes = g_input_stream_read_bytes_finish (G_INPUT_STREAM (source), result, &error);
  gsize length = 0;
  const guint8 *data = bytes == NULL ? NULL : g_bytes_get_data (bytes, &length);
  QuotaUsageSnapshot *snapshot = NULL;
  gchar *settings_json = NULL;
  guint8 *newline;

  if (bytes == NULL)
    {
      quota_ipc_request_finish (request, NULL, error);
      return;
    }
  if (length == 0)
    {
      g_bytes_unref (bytes);
      error = g_error_new_literal (G_IO_ERROR, G_IO_ERROR_PARTIAL_INPUT, "QuotaBar daemon closed the connection before the response ended");
      quota_ipc_request_finish (request, NULL, error);
      return;
    }

  newline = memchr (data, '\n', length);
  if (newline != NULL)
    {
      gsize line_length = request->response->len + (gsize) (newline - data);
      gchar *line;
      if (line_length > QUOTA_IPC_MAX_MESSAGE_BYTES)
        error = g_error_new_literal (G_IO_ERROR, G_IO_ERROR_INVALID_DATA, "QuotaBar daemon response exceeded the message limit");
      else
        {
          g_byte_array_append (request->response, data, (guint) (newline - data));
          line = g_strndup ((const gchar *) request->response->data, request->response->len);
          if (quota_ipc_response_is_valid (request, line, &error))
            {
              if (g_str_equal (request->method, "get_snapshot"))
                snapshot = quota_usage_snapshot_parse (line, &error);
              else if (g_str_equal (request->method, "get_settings") ||
                       g_str_equal (request->method, "update_settings"))
                settings_json = quota_ipc_response_result_json (line, &error);
            }
          g_free (line);
        }
      g_bytes_unref (bytes);
      if (request->settings_callback != NULL)
        {
          request->settings_callback (request->client, settings_json, error, request->user_data);
          request->settings_callback = NULL;
        }
      g_free (settings_json);
      quota_ipc_request_finish (request, snapshot, error);
      return;
    }

  g_byte_array_append (request->response, data, (guint) length);
  g_bytes_unref (bytes);
  if (request->response->len > QUOTA_IPC_MAX_MESSAGE_BYTES)
    {
      error = g_error_new_literal (G_IO_ERROR, G_IO_ERROR_INVALID_DATA, "QuotaBar daemon response exceeded the message limit");
      quota_ipc_request_finish (request, NULL, error);
      return;
    }
  quota_ipc_read_next (request);
}

static void
quota_ipc_read_next (QuotaIpcRequest *request)
{
  gsize remaining = QUOTA_IPC_MAX_MESSAGE_BYTES + 1 - request->response->len;
  gsize chunk_size = MIN ((gsize) 4096, remaining);
  g_input_stream_read_bytes_async (g_io_stream_get_input_stream (G_IO_STREAM (request->connection)),
                                   chunk_size, G_PRIORITY_DEFAULT, request->client->cancellable,
                                   quota_ipc_read_done, request);
}

static void
quota_ipc_write_done (GObject *source, GAsyncResult *result, gpointer user_data)
{
  QuotaIpcRequest *request = user_data;
  GError *error = NULL;
  gsize written = 0;

  if (!g_output_stream_write_all_finish (G_OUTPUT_STREAM (source), result, &written, &error))
    {
      quota_ipc_request_finish (request, NULL, error);
      return;
    }
  quota_ipc_read_next (request);
}

static void
quota_ipc_connect_done (GObject *source, GAsyncResult *result, gpointer user_data)
{
  QuotaIpcRequest *request = user_data;
  GError *error = NULL;
  GSocketConnection *connection = g_socket_client_connect_finish (G_SOCKET_CLIENT (source), result, &error);

  if (connection == NULL)
    {
      quota_ipc_request_finish (request, NULL, error);
      return;
    }
  request->connection = connection;
  g_output_stream_write_all_async (g_io_stream_get_output_stream (G_IO_STREAM (connection)),
                                  request->request_line, strlen (request->request_line),
                                  G_PRIORITY_DEFAULT, request->client->cancellable,
                                  quota_ipc_write_done, request);
}

static void
quota_ipc_client_start (QuotaIpcClient *client, const gchar *method,
                        const gchar *params_json, QuotaIpcCallback callback,
                        QuotaIpcSettingsCallback settings_callback, gpointer user_data)
{
  QuotaIpcRequest *request;
  GSocketClient *socket_client;
  GSocketAddress *address;

  if (client->in_flight)
    {
      GError *error = g_error_new_literal (G_IO_ERROR, G_IO_ERROR_PENDING, "A QuotaBar request is already in progress");
      if (settings_callback != NULL)
        settings_callback (client, NULL, error, user_data);
      else if (callback != NULL)
        callback (client, NULL, error, user_data);
      g_error_free (error);
      return;
    }
  client->in_flight = TRUE;
  g_cancellable_reset (client->cancellable);
  request = g_new0 (QuotaIpcRequest, 1);
  request->client = g_object_ref (client);
  request->method = g_strdup (method);
  request->params_json = g_strdup (params_json == NULL ? "{}" : params_json);
  request->request_id = g_strdup_printf ("xfce-%" G_GUINT64_FORMAT, ++client->sequence);
  request->request_line = g_strdup_printf ("{\"version\":1,\"id\":\"%s\",\"method\":\"%s\",\"params\":%s}\n",
                                           request->request_id, method, request->params_json);
  request->response = g_byte_array_new ();
  request->callback = callback;
  request->settings_callback = settings_callback;
  request->user_data = user_data;
  client->active_request = request;
  request->timeout_source = g_timeout_add_seconds (5, quota_ipc_request_timeout, request);
  socket_client = g_socket_client_new ();
  g_socket_client_set_timeout (socket_client, 5);
  address = g_unix_socket_address_new (client->socket_path);
  g_socket_client_connect_async (socket_client, G_SOCKET_CONNECTABLE (address),
                                 client->cancellable, quota_ipc_connect_done, request);
  g_object_unref (address);
  g_object_unref (socket_client);
}

void
quota_ipc_client_request_snapshot (QuotaIpcClient *client, QuotaIpcCallback callback, gpointer user_data)
{
  g_return_if_fail (QUOTA_IS_IPC_CLIENT (client));
  g_return_if_fail (callback != NULL);
  quota_ipc_client_start (client, "get_snapshot", "{}", callback, NULL, user_data);
}

void
quota_ipc_client_request_refresh (QuotaIpcClient *client, QuotaIpcCallback callback, gpointer user_data)
{
  g_return_if_fail (QUOTA_IS_IPC_CLIENT (client));
  g_return_if_fail (callback != NULL);
  if (client->in_flight)
    {
      if (client->active_request != NULL &&
          g_strcmp0 (client->active_request->method, "refresh") != 0 &&
          client->queued_refresh_callback == NULL)
        {
          client->queued_refresh_callback = callback;
          client->queued_refresh_user_data = user_data;
        }
      return;
    }
  quota_ipc_client_start (client, "refresh", "{}", callback, NULL, user_data);
}

void
quota_ipc_client_request_settings (QuotaIpcClient *client,
                                   QuotaIpcSettingsCallback callback,
                                   gpointer user_data)
{
  g_return_if_fail (QUOTA_IS_IPC_CLIENT (client));
  g_return_if_fail (callback != NULL);
  quota_ipc_client_start (client, "get_settings", "{}", NULL, callback, user_data);
}

void
quota_ipc_client_update_settings (QuotaIpcClient *client, const gchar *patch_json,
                                  QuotaIpcSettingsCallback callback, gpointer user_data)
{
  JsonParser *parser;
  GError *error = NULL;
  g_return_if_fail (QUOTA_IS_IPC_CLIENT (client));
  g_return_if_fail (patch_json != NULL && callback != NULL);
  parser = json_parser_new ();
  if (!json_parser_load_from_data (parser, patch_json, -1, &error) ||
      !JSON_NODE_HOLDS_OBJECT (json_parser_get_root (parser)))
    {
      if (error == NULL)
        error = g_error_new_literal (G_IO_ERROR, G_IO_ERROR_INVALID_ARGUMENT,
                                     "Settings patch must be a JSON object");
      callback (client, NULL, error, user_data);
      g_error_free (error);
      g_object_unref (parser);
      return;
    }
  g_object_unref (parser);
  quota_ipc_client_start (client, "update_settings", patch_json, NULL, callback, user_data);
}

void
quota_ipc_client_cancel (QuotaIpcClient *client)
{
  g_return_if_fail (QUOTA_IS_IPC_CLIENT (client));
  client->queued_refresh_callback = NULL;
  client->queued_refresh_user_data = NULL;
  if (client->active_request != NULL)
    {
      client->active_request->callback = NULL;
      client->active_request->settings_callback = NULL;
      client->active_request->user_data = NULL;
    }
  g_cancellable_cancel (client->cancellable);
}
