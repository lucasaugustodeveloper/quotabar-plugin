#include <libxfce4panel/xfce-panel-plugin.h>
#pragma GCC diagnostic push
#pragma GCC diagnostic ignored "-Wpedantic"
#pragma GCC diagnostic ignored "-Wvariadic-macros"
#include <libxfce4panel/xfce-panel-macros.h>

#include "ipc-client.h"
#include "presentation.h"

typedef struct
{
  XfcePanelPlugin *plugin;
  GtkWidget *event_box;
  GtkWidget *root;
  GtkWidget *status;
  GtkCssProvider *css_provider;
  GdkScreen *screen;
  QuotaIpcClient *ipc;
  QuotaUsageSnapshot *snapshot;
  guint poll_source;
  gboolean stale;
} QuotaBarPlugin;

static void
append_window (GtkWidget *provider_box, const QuotaUsageWindow *window, const gchar *tooltip)
{
  GtkWidget *row = gtk_box_new (GTK_ORIENTATION_HORIZONTAL, 4);
  QuotaPanelWindowDisplay display;
  GtkWidget *mark;
  GtkWidget *bar = NULL;
  GtkWidget *percent_label;

  quota_panel_window_display_init (&display, window);
  mark = gtk_label_new (display.period_mark);
  gtk_widget_set_tooltip_text (mark, tooltip);
  if (display.show_bar)
    {
      bar = gtk_progress_bar_new ();
      gtk_widget_set_size_request (bar, 34, 5);
      gtk_widget_set_valign (bar, GTK_ALIGN_CENTER);
      gtk_progress_bar_set_fraction (GTK_PROGRESS_BAR (bar), display.fraction);
      gtk_style_context_add_class (gtk_widget_get_style_context (bar), display.usage_class);
      gtk_widget_set_tooltip_text (bar, tooltip);
    }
  percent_label = gtk_label_new (display.percent_text);
  gtk_widget_set_tooltip_text (percent_label, tooltip);
  gtk_box_pack_start (GTK_BOX (row), mark, FALSE, FALSE, 0);
  if (bar != NULL)
    gtk_box_pack_start (GTK_BOX (row), bar, TRUE, TRUE, 0);
  gtk_box_pack_start (GTK_BOX (row), percent_label, FALSE, FALSE, 0);
  gtk_box_pack_start (GTK_BOX (provider_box), row, FALSE, FALSE, 0);
  quota_panel_window_display_clear (&display);
}

static gboolean
snapshot_has_stale_provider (const QuotaUsageSnapshot *snapshot)
{
  guint i;
  if (quota_usage_snapshot_is_stale (snapshot))
    return TRUE;
  for (i = 0; i < quota_usage_snapshot_get_provider_count (snapshot); i++)
    {
      const QuotaProviderUsage *provider = quota_usage_snapshot_get_provider_at (snapshot, i);
      if (g_strcmp0 (quota_provider_usage_get_status (provider), "error") == 0)
        return TRUE;
    }
  return FALSE;
}

static gchar *
snapshot_tooltip (const QuotaBarPlugin *state)
{
  static const gchar *provider_ids[] = { "codex", "claude", "gemini" };
  GString *tooltip = g_string_new ("QuotaBar");
  guint i;

  if (state->snapshot == NULL)
    g_string_append_printf (tooltip, " · %s", state->stale ? "stale" : "offline");
  else
    for (i = 0; i < G_N_ELEMENTS (provider_ids); i++)
      {
        const QuotaProviderUsage *provider = quota_usage_snapshot_get_provider (state->snapshot, provider_ids[i]);
        gchar *provider_tip = quota_panel_provider_tooltip (provider, state->stale);
        g_string_append_printf (tooltip, "\n\n%s\n%s",
                                quota_panel_provider_name (provider_ids[i]), provider_tip);
        g_free (provider_tip);
      }
  return g_string_free (tooltip, FALSE);
}

static GtkWidget *
render_provider (const gchar *provider_id, const QuotaProviderUsage *provider,
                 gboolean stale, gboolean compact)
{
  GtkWidget *provider_box = gtk_box_new (compact ? GTK_ORIENTATION_HORIZONTAL : GTK_ORIENTATION_VERTICAL,
                                        compact ? 5 : 1);
  GtkWidget *heading = gtk_box_new (GTK_ORIENTATION_HORIZONTAL, 3);
  GtkWidget *badge = gtk_label_new (quota_panel_provider_mark (provider_id));
  GtkWidget *title = gtk_label_new (quota_panel_provider_name (provider_id));
  gchar *tip = quota_panel_provider_tooltip (provider, stale);
  guint count = provider == NULL ? 0 : quota_provider_usage_get_window_count (provider);
  guint i;

  gtk_style_context_add_class (gtk_widget_get_style_context (badge), "provider-badge");
  if (g_strcmp0 (provider_id, "codex") == 0)
    gtk_style_context_add_class (gtk_widget_get_style_context (badge), "provider-codex");
  else if (g_strcmp0 (provider_id, "claude") == 0)
    gtk_style_context_add_class (gtk_widget_get_style_context (badge), "provider-claude");
  else if (g_strcmp0 (provider_id, "gemini") == 0)
    gtk_style_context_add_class (gtk_widget_get_style_context (badge), "provider-gemini");
  gtk_widget_set_tooltip_text (heading, tip);
  gtk_widget_set_tooltip_text (badge, tip);
  gtk_widget_set_tooltip_text (title, tip);
  gtk_box_pack_start (GTK_BOX (heading), badge, FALSE, FALSE, 0);
  gtk_box_pack_start (GTK_BOX (heading), title, FALSE, FALSE, 0);
  gtk_box_pack_start (GTK_BOX (provider_box), heading, FALSE, FALSE, 0);
  if (count == 0)
    {
      GtkWidget *missing = gtk_label_new ("N/D");
      gtk_widget_set_halign (missing, GTK_ALIGN_START);
      gtk_widget_set_tooltip_text (missing, tip);
      gtk_box_pack_start (GTK_BOX (provider_box), missing, FALSE, FALSE, 0);
    }
  else
    for (i = 0; i < count; i++)
      append_window (provider_box, quota_provider_usage_get_window (provider, i), tip);
  gtk_widget_set_tooltip_text (provider_box, tip);
  g_free (tip);
  return provider_box;
}

static void
render_snapshot (QuotaBarPlugin *state)
{
  GList *children = gtk_container_get_children (GTK_CONTAINER (state->root));
  GList *item;
  GtkOrientation orientation = xfce_panel_plugin_get_orientation (state->plugin);
  gboolean compact = orientation == GTK_ORIENTATION_HORIZONTAL &&
                     xfce_panel_plugin_get_size (state->plugin) <= 32;
  guint i;

  for (item = children; item != NULL; item = item->next)
    gtk_widget_destroy (GTK_WIDGET (item->data));
  g_list_free (children);
  {
    gchar *tooltip = snapshot_tooltip (state);
    gtk_widget_set_tooltip_text (state->event_box, tooltip);
    g_free (tooltip);
  }
  state->status = gtk_label_new ("");
  gtk_orientable_set_orientation (GTK_ORIENTABLE (state->root), orientation);
  gtk_box_set_spacing (GTK_BOX (state->root), orientation == GTK_ORIENTATION_HORIZONTAL ? 8 : 2);
  gtk_box_pack_start (GTK_BOX (state->root), state->status, FALSE, FALSE, 0);
  if (state->snapshot == NULL)
    {
      gtk_label_set_text (GTK_LABEL (state->status), state->stale ? "stale" : "offline");
      gtk_widget_show_all (state->root);
      return;
    }

  gtk_label_set_text (GTK_LABEL (state->status), state->stale || snapshot_has_stale_provider (state->snapshot)
                                                        ? "!" : "");
  {
    static const gchar *provider_ids[] = { "codex", "claude", "gemini" };
    for (i = 0; i < G_N_ELEMENTS (provider_ids); i++)
    {
      const QuotaProviderUsage *provider = quota_usage_snapshot_get_provider (state->snapshot, provider_ids[i]);
      GtkWidget *provider_box = render_provider (provider_ids[i], provider, state->stale, compact);
      gtk_box_pack_start (GTK_BOX (state->root), provider_box, FALSE, FALSE, 0);
    }
  }
  gtk_widget_show_all (state->root);
}

static void
snapshot_received (QuotaIpcClient *client, QuotaUsageSnapshot *snapshot,
                  const GError *error, gpointer user_data)
{
  QuotaBarPlugin *state = user_data;
  (void) client;
  if (g_error_matches (error, G_IO_ERROR, G_IO_ERROR_PENDING))
    return;
  if (error != NULL || snapshot == NULL)
    state->stale = state->snapshot != NULL;
  else
    {
      quota_usage_snapshot_free (state->snapshot);
      state->snapshot = snapshot;
      state->stale = quota_usage_snapshot_is_stale (snapshot);
    }
  render_snapshot (state);
}

static gboolean
poll_daemon (gpointer user_data)
{
  QuotaBarPlugin *state = user_data;
  quota_ipc_client_request_snapshot (state->ipc, snapshot_received, state);
  return G_SOURCE_CONTINUE;
}

static void
refresh_received (QuotaIpcClient *client, QuotaUsageSnapshot *snapshot,
                  const GError *error, gpointer user_data)
{
  QuotaBarPlugin *state = user_data;
  (void) snapshot;
  if (g_error_matches (error, G_IO_ERROR, G_IO_ERROR_PENDING))
    return;
  if (error != NULL)
    {
      state->stale = state->snapshot != NULL;
      render_snapshot (state);
      return;
    }
  quota_ipc_client_request_snapshot (client, snapshot_received, state);
}

static void
on_refresh (GtkMenuItem *item, gpointer user_data)
{
  QuotaBarPlugin *state = user_data;
  (void) item;
  quota_ipc_client_request_refresh (state->ipc, refresh_received, state);
}

static void
on_properties (XfcePanelPlugin *plugin, gpointer user_data)
{
  GtkWidget *dialog = gtk_message_dialog_new (NULL, GTK_DIALOG_DESTROY_WITH_PARENT,
                                               GTK_MESSAGE_INFO, GTK_BUTTONS_CLOSE,
                                               "As preferências compartilhadas serão conectadas na T08.");
  (void) user_data;
  gtk_window_set_title (GTK_WINDOW (dialog), "QuotaBar — Propriedades");
  xfce_panel_plugin_take_window (plugin, GTK_WINDOW (dialog));
  g_signal_connect_swapped (dialog, "response", G_CALLBACK (gtk_widget_destroy), dialog);
  gtk_widget_show (dialog);
}

static void
on_dashboard (GtkMenuItem *item, gpointer user_data)
{
  const gchar *argv[] = { "quotabar-desktop", NULL };
  GError *error = NULL;
  (void) item;
  (void) user_data;
  if (!g_spawn_async (NULL, (gchar **) argv, NULL, G_SPAWN_SEARCH_PATH, NULL, NULL, NULL, &error))
    {
      GtkWidget *dialog = gtk_message_dialog_new (NULL, GTK_DIALOG_DESTROY_WITH_PARENT,
                                                   GTK_MESSAGE_INFO, GTK_BUTTONS_CLOSE,
                                                   "O dashboard opcional não está instalado.");
      g_clear_error (&error);
      g_signal_connect_swapped (dialog, "response", G_CALLBACK (gtk_widget_destroy), dialog);
      gtk_widget_show (dialog);
    }
}

static gboolean
on_panel_size_changed (XfcePanelPlugin *plugin, gint size, gpointer user_data)
{
  QuotaBarPlugin *state = user_data;
  GtkOrientation orientation = xfce_panel_plugin_get_orientation (plugin);
  gtk_widget_set_size_request (state->root,
                               orientation == GTK_ORIENTATION_HORIZONTAL ? -1 : size,
                               orientation == GTK_ORIENTATION_VERTICAL ? -1 : size);
  return TRUE;
}

static void
on_panel_orientation_changed (XfcePanelPlugin *plugin, GtkOrientation orientation, gpointer user_data)
{
  QuotaBarPlugin *state = user_data;
  gint size = xfce_panel_plugin_get_size (plugin);
  gtk_orientable_set_orientation (GTK_ORIENTABLE (state->root), orientation);
  gtk_widget_set_size_request (state->root,
                               orientation == GTK_ORIENTATION_HORIZONTAL ? -1 : size,
                               orientation == GTK_ORIENTATION_VERTICAL ? -1 : size);
  render_snapshot (state);
}

static void
on_free_data (XfcePanelPlugin *plugin, gpointer user_data)
{
  QuotaBarPlugin *state = user_data;
  g_signal_handlers_disconnect_by_data (plugin, state);
  if (state->poll_source != 0)
    g_source_remove (state->poll_source);
  quota_ipc_client_cancel (state->ipc);
  g_clear_object (&state->ipc);
  if (state->css_provider != NULL && state->screen != NULL)
    gtk_style_context_remove_provider_for_screen (state->screen, GTK_STYLE_PROVIDER (state->css_provider));
  g_clear_object (&state->css_provider);
  quota_usage_snapshot_free (state->snapshot);
  g_free (state);
}

G_MODULE_EXPORT void
quotabar_plugin_init (XfcePanelPlugin *plugin)
{
  QuotaBarPlugin *state = g_new0 (QuotaBarPlugin, 1);
  GtkWidget *event_box;
  GtkWidget *refresh_item = gtk_menu_item_new_with_label ("Atualizar agora");
  GtkWidget *properties_item = gtk_menu_item_new_with_label ("Propriedades");
  GtkWidget *dashboard_item = gtk_menu_item_new_with_label ("Abrir dashboard");

  state->plugin = plugin;
  event_box = gtk_event_box_new ();
  state->event_box = event_box;
  gtk_event_box_set_visible_window (GTK_EVENT_BOX (event_box), FALSE);
  state->root = gtk_box_new (xfce_panel_plugin_get_orientation (plugin), 4);
  gtk_style_context_add_class (gtk_widget_get_style_context (state->root), "quotabar-panel");
  state->status = gtk_label_new ("…");
  state->ipc = quota_ipc_client_new ();
  {
    state->css_provider = gtk_css_provider_new ();
    state->screen = gtk_widget_get_screen (state->root);
    GError *css_error = NULL;
    gtk_css_provider_load_from_data (state->css_provider,
      ".provider-badge { font-weight: bold; padding: 0 3px; border-radius: 4px; }"
      ".quotabar-panel label { font-size: 10px; }"
      ".provider-codex { background-color: #6e6a86; color: #e0def4; }"
      ".provider-claude { background-color: #ebbcba; color: #191724; }"
      ".provider-gemini { background-color: #9ccfd8; color: #191724; }"
      "progressbar.usage-low progress { background-color: #9ccfd8; }"
      "progressbar.usage-medium progress { background-color: #f6c177; }"
      "progressbar.usage-high progress { background-color: #eb6f92; }",
      -1, &css_error);
    if (css_error == NULL)
      gtk_style_context_add_provider_for_screen (state->screen,
                                                 GTK_STYLE_PROVIDER (state->css_provider),
                                                 GTK_STYLE_PROVIDER_PRIORITY_APPLICATION);
    g_clear_error (&css_error);
  }
  gtk_container_add (GTK_CONTAINER (event_box), state->root);
  gtk_container_add (GTK_CONTAINER (plugin), event_box);
  gtk_box_pack_start (GTK_BOX (state->root), state->status, FALSE, FALSE, 0);
  gtk_widget_show_all (event_box);
  xfce_panel_plugin_set_small (plugin, TRUE);
  xfce_panel_plugin_add_action_widget (plugin, event_box);

  g_signal_connect (refresh_item, "activate", G_CALLBACK (on_refresh), state);
  g_signal_connect_swapped (properties_item, "activate", G_CALLBACK (xfce_panel_plugin_menu_show_configure), plugin);
  g_signal_connect (plugin, "configure-plugin", G_CALLBACK (on_properties), state);
  g_signal_connect (dashboard_item, "activate", G_CALLBACK (on_dashboard), state);
  xfce_panel_plugin_menu_insert_item (plugin, GTK_MENU_ITEM (refresh_item));
  xfce_panel_plugin_menu_insert_item (plugin, GTK_MENU_ITEM (properties_item));
  xfce_panel_plugin_menu_insert_item (plugin, GTK_MENU_ITEM (dashboard_item));
  gtk_widget_show (refresh_item);
  gtk_widget_show (properties_item);
  gtk_widget_show (dashboard_item);
  g_signal_connect (plugin, "size-changed", G_CALLBACK (on_panel_size_changed), state);
  g_signal_connect (plugin, "orientation-changed", G_CALLBACK (on_panel_orientation_changed), state);
  g_signal_connect (plugin, "free-data", G_CALLBACK (on_free_data), state);

  poll_daemon (state);
  state->poll_source = g_timeout_add_seconds (5, poll_daemon, state);
}

XFCE_PANEL_PLUGIN_REGISTER (quotabar_plugin_init)
#pragma GCC diagnostic pop
