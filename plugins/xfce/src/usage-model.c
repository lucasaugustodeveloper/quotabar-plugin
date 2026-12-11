#include "usage-model.h"

#include <json-glib/json-glib.h>
#include <math.h>

struct _QuotaUsageWindow
{
  gchar *id;
  gchar *label;
  gchar *period;
  gchar *model;
  gchar *resets_at;
  gboolean has_used_percent;
  gdouble used_percent;
  gboolean has_remaining_percent;
  gdouble remaining_percent;
};

struct _QuotaProviderUsage
{
  gchar *provider;
  gchar *source;
  gchar *status;
  gchar *updated_at;
  GPtrArray *windows;
};

struct _QuotaUsageSnapshot
{
  gboolean stale;
  GPtrArray *providers;
};

gboolean
quota_usage_snapshot_equal (const QuotaUsageSnapshot *a, const QuotaUsageSnapshot *b)
{
  guint i;
  if (a == b)
    return TRUE;
  if (a == NULL || b == NULL || a->stale != b->stale || a->providers->len != b->providers->len)
    return FALSE;
  for (i = 0; i < a->providers->len; i++)
    {
      const QuotaProviderUsage *left = g_ptr_array_index (a->providers, i);
      const QuotaProviderUsage *right = g_ptr_array_index (b->providers, i);
      guint j;
      if (g_strcmp0 (left->provider, right->provider) != 0 ||
          g_strcmp0 (left->source, right->source) != 0 ||
          g_strcmp0 (left->status, right->status) != 0 ||
          g_strcmp0 (left->updated_at, right->updated_at) != 0 ||
          left->windows->len != right->windows->len)
        return FALSE;
      for (j = 0; j < left->windows->len; j++)
        {
          const QuotaUsageWindow *lw = g_ptr_array_index (left->windows, j);
          const QuotaUsageWindow *rw = g_ptr_array_index (right->windows, j);
          if (g_strcmp0 (lw->id, rw->id) != 0 ||
              g_strcmp0 (lw->label, rw->label) != 0 ||
              g_strcmp0 (lw->period, rw->period) != 0 ||
              g_strcmp0 (lw->model, rw->model) != 0 ||
              g_strcmp0 (lw->resets_at, rw->resets_at) != 0 ||
              lw->has_used_percent != rw->has_used_percent ||
              lw->has_remaining_percent != rw->has_remaining_percent ||
              (lw->has_used_percent && lw->used_percent != rw->used_percent) ||
              (lw->has_remaining_percent && lw->remaining_percent != rw->remaining_percent))
            return FALSE;
        }
    }
  return TRUE;
}

G_DEFINE_QUARK (quota-usage-model-error-quark, quota_usage_model_error)

static void
usage_window_free (gpointer data)
{
  QuotaUsageWindow *window = data;
  g_free (window->id);
  g_free (window->label);
  g_free (window->period);
  g_free (window->model);
  g_free (window->resets_at);
  g_free (window);
}

static void
provider_usage_free (gpointer data)
{
  QuotaProviderUsage *provider = data;
  g_free (provider->provider);
  g_free (provider->source);
  g_free (provider->status);
  g_free (provider->updated_at);
  g_ptr_array_unref (provider->windows);
  g_free (provider);
}

static gboolean
fail_invalid (GError **error, const gchar *message)
{
  g_set_error_literal (error, QUOTA_USAGE_MODEL_ERROR, QUOTA_USAGE_MODEL_ERROR_INVALID_DATA, message);
  return FALSE;
}

static const gchar *
required_string (JsonObject *object, const gchar *key, GError **error)
{
  JsonNode *node = json_object_get_member (object, key);

  if (node == NULL || JSON_NODE_HOLDS_NULL (node) || !JSON_NODE_HOLDS_VALUE (node) ||
      json_node_get_value_type (node) != G_TYPE_STRING || json_node_get_string (node)[0] == '\0')
    {
      fail_invalid (error, "Snapshot contains an invalid required string");
      return NULL;
    }
  return json_node_get_string (node);
}

static gchar *
optional_string (JsonObject *object, const gchar *key, GError **error)
{
  JsonNode *node = json_object_get_member (object, key);

  if (node == NULL || JSON_NODE_HOLDS_NULL (node))
    return NULL;
  if (!JSON_NODE_HOLDS_VALUE (node) || json_node_get_value_type (node) != G_TYPE_STRING)
    {
      fail_invalid (error, "Snapshot contains an invalid optional string");
      return NULL;
    }
  return g_strdup (json_node_get_string (node));
}

static gboolean
read_percent (JsonObject *object, const gchar *key, gboolean *has_value, gdouble *value, GError **error)
{
  JsonNode *node = json_object_get_member (object, key);
  GType type;

  *has_value = FALSE;
  *value = 0.0;
  if (node == NULL || JSON_NODE_HOLDS_NULL (node))
    return TRUE;
  if (!JSON_NODE_HOLDS_VALUE (node))
    return fail_invalid (error, "Snapshot contains an invalid percentage");

  type = json_node_get_value_type (node);
  if (type == G_TYPE_DOUBLE)
    *value = json_node_get_double (node);
  else if (type == G_TYPE_INT64 || type == G_TYPE_INT || type == G_TYPE_UINT64 || type == G_TYPE_UINT)
    *value = (gdouble) json_node_get_int (node);
  else
    return fail_invalid (error, "Snapshot contains an invalid percentage");

  if (!isfinite (*value) || *value < 0.0 || *value > 100.0)
    return fail_invalid (error, "Snapshot contains an out-of-range percentage");
  *has_value = TRUE;
  return TRUE;
}

static QuotaUsageWindow *
parse_window (JsonNode *node, GError **error)
{
  JsonObject *object;
  QuotaUsageWindow *window;
  const gchar *value;

  if (node == NULL || !JSON_NODE_HOLDS_OBJECT (node))
    {
      fail_invalid (error, "Snapshot contains an invalid usage window");
      return NULL;
    }
  object = json_node_get_object (node);
  window = g_new0 (QuotaUsageWindow, 1);
  value = required_string (object, "id", error);
  if (value == NULL)
    goto invalid;
  window->id = g_strdup (value);
  value = required_string (object, "label", error);
  if (value == NULL)
    goto invalid;
  window->label = g_strdup (value);
  value = required_string (object, "period", error);
  if (value == NULL)
    goto invalid;
  window->period = g_strdup (value);
  window->model = optional_string (object, "model", error);
  if (error != NULL && *error != NULL)
    goto invalid;
  window->resets_at = optional_string (object, "resetsAt", error);
  if (error != NULL && *error != NULL)
    goto invalid;
  if (!read_percent (object, "usedPercent", &window->has_used_percent, &window->used_percent, error) ||
      !read_percent (object, "remainingPercent", &window->has_remaining_percent,
                     &window->remaining_percent, error))
    goto invalid;
  return window;

invalid:
  usage_window_free (window);
  return NULL;
}

static QuotaProviderUsage *
parse_provider (JsonNode *node, GError **error)
{
  JsonObject *object;
  JsonArray *windows;
  QuotaProviderUsage *provider;
  const gchar *value;
  guint i;

  if (node == NULL || !JSON_NODE_HOLDS_OBJECT (node))
    {
      fail_invalid (error, "Snapshot contains an invalid provider");
      return NULL;
    }
  object = json_node_get_object (node);
  provider = g_new0 (QuotaProviderUsage, 1);
  provider->windows = g_ptr_array_new_with_free_func (usage_window_free);
  value = required_string (object, "provider", error);
  if (value == NULL)
    goto invalid;
  provider->provider = g_strdup (value);
  value = required_string (object, "source", error);
  if (value == NULL)
    goto invalid;
  provider->source = g_strdup (value);
  value = required_string (object, "status", error);
  if (value == NULL)
    goto invalid;
  provider->status = g_strdup (value);
  provider->updated_at = optional_string (object, "updatedAt", error);
  if (error != NULL && *error != NULL)
    goto invalid;
  if (!json_object_has_member (object, "windows") ||
      !JSON_NODE_HOLDS_ARRAY (json_object_get_member (object, "windows")))
    {
      fail_invalid (error, "Snapshot contains an invalid window list");
      goto invalid;
    }
  windows = json_object_get_array_member (object, "windows");
  for (i = 0; i < json_array_get_length (windows); i++)
    {
      QuotaUsageWindow *window = parse_window (json_array_get_element (windows, i), error);
      if (window == NULL)
        goto invalid;
      g_ptr_array_add (provider->windows, window);
    }
  return provider;

invalid:
  provider_usage_free (provider);
  return NULL;
}

QuotaUsageSnapshot *
quota_usage_snapshot_parse (const gchar *json, GError **error)
{
  JsonParser *parser;
  JsonNode *root;
  JsonObject *envelope;
  JsonObject *result;
  JsonArray *providers;
  QuotaUsageSnapshot *snapshot;
  guint i;

  g_return_val_if_fail (json != NULL, NULL);
  parser = json_parser_new ();
  if (!json_parser_load_from_data (parser, json, -1, error))
    {
      g_object_unref (parser);
      return NULL;
    }
  root = json_parser_get_root (parser);
  if (!JSON_NODE_HOLDS_OBJECT (root))
    {
      fail_invalid (error, "Snapshot envelope is invalid");
      g_object_unref (parser);
      return NULL;
    }
  envelope = json_node_get_object (root);
  if (!json_object_has_member (envelope, "result") ||
      !JSON_NODE_HOLDS_OBJECT (json_object_get_member (envelope, "result")))
    {
      fail_invalid (error, "Snapshot response has no result object");
      g_object_unref (parser);
      return NULL;
    }
  result = json_object_get_object_member (envelope, "result");
  if (!json_object_has_member (result, "providers") ||
      !JSON_NODE_HOLDS_ARRAY (json_object_get_member (result, "providers")))
    {
      fail_invalid (error, "Snapshot response has no provider list");
      g_object_unref (parser);
      return NULL;
    }
  snapshot = g_new0 (QuotaUsageSnapshot, 1);
  snapshot->providers = g_ptr_array_new_with_free_func (provider_usage_free);
  if (json_object_has_member (result, "stale"))
    {
      JsonNode *stale = json_object_get_member (result, "stale");
      if (!JSON_NODE_HOLDS_VALUE (stale) || json_node_get_value_type (stale) != G_TYPE_BOOLEAN)
        {
          fail_invalid (error, "Snapshot stale state is invalid");
          goto invalid;
        }
      snapshot->stale = json_node_get_boolean (stale);
    }
  providers = json_object_get_array_member (result, "providers");
  for (i = 0; i < json_array_get_length (providers); i++)
    {
      QuotaProviderUsage *provider = parse_provider (json_array_get_element (providers, i), error);
      if (provider == NULL)
        goto invalid;
      g_ptr_array_add (snapshot->providers, provider);
    }
  g_object_unref (parser);
  return snapshot;

invalid:
  quota_usage_snapshot_free (snapshot);
  g_object_unref (parser);
  return NULL;
}

void
quota_usage_snapshot_free (QuotaUsageSnapshot *snapshot)
{
  if (snapshot == NULL)
    return;
  g_ptr_array_unref (snapshot->providers);
  g_free (snapshot);
}

guint
quota_usage_snapshot_get_provider_count (const QuotaUsageSnapshot *snapshot)
{
  return snapshot == NULL ? 0 : snapshot->providers->len;
}

const QuotaProviderUsage *
quota_usage_snapshot_get_provider (const QuotaUsageSnapshot *snapshot, const gchar *provider_name)
{
  guint i;
  if (snapshot == NULL || provider_name == NULL)
    return NULL;
  for (i = 0; i < snapshot->providers->len; i++)
    {
      const QuotaProviderUsage *provider = g_ptr_array_index (snapshot->providers, i);
      if (g_strcmp0 (provider->provider, provider_name) == 0)
        return provider;
    }
  return NULL;
}

const QuotaProviderUsage *
quota_usage_snapshot_get_provider_at (const QuotaUsageSnapshot *snapshot, guint index)
{
  return snapshot == NULL || index >= snapshot->providers->len
           ? NULL : g_ptr_array_index (snapshot->providers, index);
}

gboolean quota_usage_snapshot_is_stale (const QuotaUsageSnapshot *snapshot) { return snapshot != NULL && snapshot->stale; }
const gchar *quota_provider_usage_get_name (const QuotaProviderUsage *provider) { return provider == NULL ? NULL : provider->provider; }
const gchar *quota_provider_usage_get_source (const QuotaProviderUsage *provider) { return provider == NULL ? NULL : provider->source; }
const gchar *quota_provider_usage_get_status (const QuotaProviderUsage *provider) { return provider == NULL ? NULL : provider->status; }
const gchar *quota_provider_usage_get_updated_at (const QuotaProviderUsage *provider) { return provider == NULL ? NULL : provider->updated_at; }
guint quota_provider_usage_get_window_count (const QuotaProviderUsage *provider) { return provider == NULL ? 0 : provider->windows->len; }
const QuotaUsageWindow *quota_provider_usage_get_window (const QuotaProviderUsage *provider, guint index) { return provider == NULL || index >= provider->windows->len ? NULL : g_ptr_array_index (provider->windows, index); }
const gchar *quota_usage_window_get_id (const QuotaUsageWindow *window) { return window == NULL ? NULL : window->id; }
const gchar *quota_usage_window_get_label (const QuotaUsageWindow *window) { return window == NULL ? NULL : window->label; }
const gchar *quota_usage_window_get_period (const QuotaUsageWindow *window) { return window == NULL ? NULL : window->period; }
const gchar *quota_usage_window_get_model (const QuotaUsageWindow *window) { return window == NULL ? NULL : window->model; }
const gchar *quota_usage_window_get_resets_at (const QuotaUsageWindow *window) { return window == NULL ? NULL : window->resets_at; }

gboolean
quota_usage_window_get_percent (const QuotaUsageWindow *window, gboolean remaining, gdouble *percent)
{
  gboolean available;
  if (window == NULL || percent == NULL)
    return FALSE;
  available = remaining ? window->has_remaining_percent : window->has_used_percent;
  if (!available)
    return FALSE;
  *percent = remaining ? window->remaining_percent : window->used_percent;
  return TRUE;
}
