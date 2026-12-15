#include "presentation.h"

#include <json-glib/json-glib.h>

gboolean
quota_panel_settings_equal (const gchar *a, const gchar *b)
{
  JsonParser *left;
  JsonParser *right;
  gboolean equal;

  if (g_strcmp0 (a, b) == 0)
    return TRUE;
  if (a == NULL || b == NULL)
    return FALSE;

  left = json_parser_new ();
  right = json_parser_new ();
  equal = json_parser_load_from_data (left, a, -1, NULL) &&
          json_parser_load_from_data (right, b, -1, NULL) &&
          json_node_equal (json_parser_get_root (left), json_parser_get_root (right));
  g_object_unref (left);
  g_object_unref (right);
  return equal;
}

const gchar *
quota_panel_provider_name (const gchar *provider)
{
  if (g_strcmp0 (provider, "codex") == 0)
    return "Codex";
  if (g_strcmp0 (provider, "claude") == 0)
    return "Claude";
  if (g_strcmp0 (provider, "gemini") == 0)
    return "Gemini";
  return provider == NULL ? "?" : provider;
}

const gchar *
quota_panel_provider_mark (const gchar *provider)
{
  if (g_strcmp0 (provider, "codex") == 0)
    return "∞";
  if (g_strcmp0 (provider, "claude") == 0)
    return "✳";
  if (g_strcmp0 (provider, "gemini") == 0)
    return "✦";
  return "?";
}

const gchar *
quota_panel_window_mark (const gchar *period, const gchar *label)
{
  if (g_strcmp0 (period, "session") == 0)
    return "S";
  if (g_strcmp0 (period, "daily") == 0)
    return "D";
  if (g_strcmp0 (period, "weekly") == 0)
    return "W";
  if (g_strcmp0 (period, "monthly") == 0)
    return "M";
  return label == NULL || label[0] == '\0' ? "?" : label;
}

const gchar *
quota_panel_usage_color_class (gdouble used_percent)
{
  if (used_percent < 75.0)
    return "usage-low";
  if (used_percent < 90.0)
    return "usage-medium";
  return "usage-high";
}

void
quota_panel_window_display_init (QuotaPanelWindowDisplay *display, const QuotaUsageWindow *window)
{
  quota_panel_window_display_init_for_mode (display, window, FALSE);
}

void
quota_panel_window_display_init_for_mode (QuotaPanelWindowDisplay *display,
                                          const QuotaUsageWindow *window,
                                          gboolean show_remaining)
{
  gdouble used_percent;
  gdouble display_percent;

  g_return_if_fail (display != NULL);
  display->period_mark = quota_panel_window_mark (quota_usage_window_get_period (window),
                                                 quota_usage_window_get_label (window));
  display->usage_class = NULL;
  display->show_bar = quota_usage_window_get_percent (window, FALSE, &used_percent) &&
                      quota_usage_window_get_percent (window, show_remaining, &display_percent);
  display->fraction = display->show_bar ? display_percent / 100.0 : 0.0;
  if (display->show_bar)
    {
      display->usage_class = quota_panel_usage_color_class (used_percent);
      display->percent_text = g_strdup_printf ("%.0f%%", display_percent);
    }
  else
    display->percent_text = g_strdup ("N/D");
}

void
quota_panel_window_display_clear (QuotaPanelWindowDisplay *display)
{
  if (display == NULL)
    return;
  g_clear_pointer (&display->percent_text, g_free);
}

static const gchar *
provider_status_label (const gchar *status, gboolean stale)
{
  if (stale || g_strcmp0 (status, "error") == 0)
    return "dados desatualizados";
  if (g_strcmp0 (status, "available") == 0)
    return "conectado";
  if (g_strcmp0 (status, "authentication_required") == 0)
    return "autenticação expirada";
  if (g_strcmp0 (status, "unavailable") == 0)
    return "indisponível";
  return status == NULL ? "indisponível" : status;
}

static const gchar *
tooltip_window_label (const QuotaProviderUsage *provider, const QuotaUsageWindow *window)
{
  const gchar *label = quota_usage_window_get_label (window);

  if (g_strcmp0 (quota_provider_usage_get_name (provider), "codex") == 0)
    {
      if (g_strcmp0 (label, "primary") == 0)
        return "session";
      if (g_strcmp0 (label, "secondary") == 0)
        return "weekly";
    }
  return label == NULL ? "?" : label;
}

gchar *
quota_panel_provider_tooltip (const QuotaProviderUsage *provider, gboolean stale)
{
  GString *text;
  guint i;

  if (provider == NULL)
    return g_strdup ("Sem dados disponíveis · N/D");
  text = g_string_new (NULL);
  g_string_append_printf (text, "%s · %s",
                          quota_provider_usage_get_source (provider),
                          provider_status_label (quota_provider_usage_get_status (provider), stale));
  if (quota_provider_usage_get_updated_at (provider) != NULL)
    g_string_append_printf (text, "\nAtualizado: %s", quota_provider_usage_get_updated_at (provider));
  for (i = 0; i < quota_provider_usage_get_window_count (provider); i++)
    {
      const QuotaUsageWindow *window = quota_provider_usage_get_window (provider, i);
      gdouble percent;
      g_string_append_printf (text, "\n%s", tooltip_window_label (provider, window));
      if (quota_usage_window_get_percent (window, FALSE, &percent))
        g_string_append_printf (text, " · %.0f%% usado", percent);
      else
        g_string_append (text, " · uso N/D");
      if (quota_usage_window_get_percent (window, TRUE, &percent))
        g_string_append_printf (text, " · %.0f%% restante", percent);
      else
        g_string_append (text, " · restante N/D");
      if (quota_usage_window_get_resets_at (window) != NULL)
        g_string_append_printf (text, " · reset %s", quota_usage_window_get_resets_at (window));
    }
  return g_string_free (text, FALSE);
}
