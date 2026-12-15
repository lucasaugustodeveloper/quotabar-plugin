#include <libxfce4panel/xfce-panel-plugin.h>
#pragma GCC diagnostic push
#pragma GCC diagnostic ignored "-Wpedantic"
#pragma GCC diagnostic ignored "-Wvariadic-macros"
#include <libxfce4panel/xfce-panel-macros.h>

#include "ipc-client.h"
#include "presentation.h"
#include "tooltip.h"

#include <json-glib/json-glib.h>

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
  GtkWidget *hover_popup;
  gchar *hover_provider_id;
  guint hover_source;
  gint hover_x;
  gint hover_y;
  gboolean pointer_inside;
  gchar *settings_json;
  guint poll_source;
  gboolean stale;
  gboolean has_rendered;
} QuotaBarPlugin;

static const gchar *provider_ids[] = { "codex", "claude", "gemini" };

static void settings_background_received (QuotaIpcClient *client,
                                         const gchar *settings_json,
                                         const GError *error,
                                         gpointer user_data);

static JsonObject *
settings_object (const QuotaBarPlugin *state, JsonParser **parser_out)
{
  JsonParser *parser;
  JsonNode *root;
  if (state->settings_json == NULL)
    return NULL;
  parser = json_parser_new ();
  if (!json_parser_load_from_data (parser, state->settings_json, -1, NULL))
    {
      g_object_unref (parser);
      return NULL;
    }
  root = json_parser_get_root (parser);
  if (!JSON_NODE_HOLDS_OBJECT (root))
    {
      g_object_unref (parser);
      return NULL;
    }
  *parser_out = parser;
  return json_node_get_object (root);
}

static gboolean
settings_provider_visible (JsonObject *settings, const gchar *provider_id)
{
  JsonArray *providers;
  guint i;
  if (settings == NULL || !json_object_has_member (settings, "visibleProviders"))
    return TRUE;
  providers = json_object_get_array_member (settings, "visibleProviders");
  for (i = 0; i < json_array_get_length (providers); i++)
    if (g_strcmp0 (json_array_get_string_element (providers, i), provider_id) == 0)
      return TRUE;
  return FALSE;
}

static gboolean
settings_window_visible (JsonObject *settings, const gchar *provider_id, const gchar *window_id)
{
  JsonArray *windows;
  guint i;
  if (settings == NULL || !json_object_has_member (settings, "visibleWindows"))
    return TRUE;
  windows = json_object_get_array_member (settings, "visibleWindows");
  for (i = 0; i < json_array_get_length (windows); i++)
    {
      JsonObject *window = json_array_get_object_element (windows, i);
      if (g_strcmp0 (json_object_get_string_member (window, "provider"), provider_id) == 0 &&
          g_strcmp0 (json_object_get_string_member (window, "windowId"), window_id) == 0)
        return json_object_get_boolean_member (window, "visible");
    }
  return TRUE;
}

static const gchar *
settings_selected_model (JsonObject *settings, const gchar *provider_id)
{
  JsonArray *models;
  guint i;
  if (settings == NULL || !json_object_has_member (settings, "selectedModels"))
    return NULL;
  models = json_object_get_array_member (settings, "selectedModels");
  for (i = 0; i < json_array_get_length (models); i++)
    {
      JsonObject *model = json_array_get_object_element (models, i);
      if (g_strcmp0 (json_object_get_string_member (model, "provider"), provider_id) == 0)
        return json_object_get_string_member (model, "model");
    }
  return NULL;
}

static void
append_window (GtkWidget *provider_box, const QuotaUsageWindow *window,
               gboolean show_remaining)
{
  GtkWidget *row = gtk_box_new (GTK_ORIENTATION_HORIZONTAL, 4);
  QuotaPanelWindowDisplay display;
  GtkWidget *mark;
  GtkWidget *bar = NULL;
  GtkWidget *percent_label;

  quota_panel_window_display_init_for_mode (&display, window, show_remaining);
  mark = gtk_label_new (display.period_mark);
  if (display.show_bar)
    {
      bar = gtk_progress_bar_new ();
      gtk_widget_set_size_request (bar, 34, 5);
      gtk_widget_set_valign (bar, GTK_ALIGN_CENTER);
      gtk_progress_bar_set_fraction (GTK_PROGRESS_BAR (bar), display.fraction);
      gtk_style_context_add_class (gtk_widget_get_style_context (bar), display.usage_class);
    }
  percent_label = gtk_label_new (display.percent_text);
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

static const gchar *
hover_provider_at (QuotaBarPlugin *state, gint x, gint y)
{
  GList *children = gtk_container_get_children (GTK_CONTAINER (state->root));
  GList *item;
  const gchar *first = NULL;
  const gchar *found = NULL;
  for (item = children; item != NULL; item = item->next)
    {
      GtkWidget *child = GTK_WIDGET (item->data);
      const gchar *id = g_object_get_data (G_OBJECT (child), "quotabar-provider-id");
      gint child_x, child_y;
      if (id == NULL)
        continue;
      if (first == NULL)
        first = id;
      if (gtk_widget_translate_coordinates (state->event_box, child, x, y,
                                            &child_x, &child_y) &&
          child_x >= 0 && child_y >= 0 &&
          child_x < gtk_widget_get_allocated_width (child) &&
          child_y < gtk_widget_get_allocated_height (child))
        {
          found = id;
          break;
        }
    }
  g_list_free (children);
  return found == NULL ? first : found;
}

static void
hover_popup_set_provider (QuotaBarPlugin *state, const gchar *provider_id)
{
  GtkWidget *child;
  if (g_strcmp0 (state->hover_provider_id, provider_id) == 0 &&
      gtk_bin_get_child (GTK_BIN (state->hover_popup)) != NULL)
    return;
  child = gtk_bin_get_child (GTK_BIN (state->hover_popup));
  if (child != NULL)
    gtk_widget_destroy (child);
  if (provider_id != NULL)
    child = quota_tooltip_create (provider_id,
             quota_usage_snapshot_get_provider (state->snapshot, provider_id), state->stale);
  else
    child = gtk_label_new (state->snapshot == NULL ? "QuotaBar · offline" :
                          "QuotaBar · nenhum provedor visível");
  gtk_container_add (GTK_CONTAINER (state->hover_popup), child);
  gtk_widget_show_all (child);
  g_free (state->hover_provider_id);
  state->hover_provider_id = g_strdup (provider_id);
}

static gboolean
show_hover_popup (gpointer user_data)
{
  QuotaBarPlugin *state = user_data;
  GdkWindow *panel_window = gtk_widget_get_window (state->event_box);
  GdkDisplay *display;
  GdkMonitor *monitor;
  GdkRectangle workarea;
  GtkRequisition natural;
  gint panel_x, panel_y, popup_x, popup_y;
  const gchar *provider_id;
  state->hover_source = 0;
  if (!state->pointer_inside || panel_window == NULL)
    return G_SOURCE_REMOVE;
  provider_id = hover_provider_at (state, state->hover_x, state->hover_y);
  hover_popup_set_provider (state, provider_id);
  gtk_widget_get_preferred_size (state->hover_popup, NULL, &natural);
  gdk_window_get_origin (panel_window, &panel_x, &panel_y);
  display = gdk_window_get_display (panel_window);
  monitor = gdk_display_get_monitor_at_window (display, panel_window);
  gdk_monitor_get_workarea (monitor, &workarea);
  popup_x = CLAMP (panel_x + state->hover_x - natural.width / 2,
                   workarea.x, MAX (workarea.x, workarea.x + workarea.width - natural.width));
  popup_y = panel_y - natural.height - 8;
  if (popup_y < workarea.y)
    popup_y = panel_y + gtk_widget_get_allocated_height (state->event_box) + 8;
  popup_y = CLAMP (popup_y, workarea.y,
                   MAX (workarea.y, workarea.y + workarea.height - natural.height));
  gtk_window_move (GTK_WINDOW (state->hover_popup), popup_x, popup_y);
  gtk_widget_show_all (state->hover_popup);
  gdk_window_set_pass_through (gtk_widget_get_window (state->hover_popup), TRUE);
  return G_SOURCE_REMOVE;
}

static void
schedule_hover_popup (QuotaBarPlugin *state, gint x, gint y)
{
  state->pointer_inside = TRUE;
  state->hover_x = x;
  state->hover_y = y;
  if (gtk_widget_get_visible (state->hover_popup))
    {
      const gchar *provider_id = hover_provider_at (state, x, y);
      if (g_strcmp0 (provider_id, state->hover_provider_id) != 0)
        show_hover_popup (state);
    }
  else if (state->hover_source == 0)
    state->hover_source = g_timeout_add (500, show_hover_popup, state);
}

static gboolean
on_hover_enter (GtkWidget *widget, GdkEventCrossing *event, gpointer user_data)
{
  (void) widget;
  schedule_hover_popup (user_data, (gint) event->x, (gint) event->y);
  return FALSE;
}

static gboolean
on_hover_motion (GtkWidget *widget, GdkEventMotion *event, gpointer user_data)
{
  (void) widget;
  schedule_hover_popup (user_data, (gint) event->x, (gint) event->y);
  return FALSE;
}

static gboolean
on_hover_leave (GtkWidget *widget, GdkEventCrossing *event, gpointer user_data)
{
  QuotaBarPlugin *state = user_data;
  (void) widget;
  if (event->detail == GDK_NOTIFY_INFERIOR)
    return FALSE;
  state->pointer_inside = FALSE;
  if (state->hover_source != 0)
    {
      g_source_remove (state->hover_source);
      state->hover_source = 0;
    }
  gtk_widget_hide (state->hover_popup);
  return FALSE;
}

static GtkWidget *
render_provider (const gchar *provider_id, const QuotaProviderUsage *provider,
                 gboolean compact, gboolean show_remaining,
                 JsonObject *settings, gint panel_size)
{
  GtkWidget *provider_box = gtk_box_new (compact ? GTK_ORIENTATION_HORIZONTAL : GTK_ORIENTATION_VERTICAL,
                                        compact ? 5 : 1);
  GtkWidget *heading = gtk_box_new (GTK_ORIENTATION_HORIZONTAL, 3);
  GtkWidget *windows_box = gtk_box_new (GTK_ORIENTATION_VERTICAL, 1);
  gchar *icon_name = g_strdup_printf ("quotabar-%s", provider_id);
  GtkWidget *badge = gtk_image_new_from_icon_name (icon_name, GTK_ICON_SIZE_MENU);
  GtkWidget *title = gtk_label_new (quota_panel_provider_name (provider_id));
  guint count = provider == NULL ? 0 : quota_provider_usage_get_window_count (provider);
  guint i;

  /* Keep the mark square and leave room for text at small panel sizes. */
  gint badge_size = CLAMP (panel_size - 8, 16, 24);
  gtk_image_set_pixel_size (GTK_IMAGE (badge), badge_size);
  gtk_widget_set_size_request (badge, badge_size, badge_size);
  gtk_widget_set_halign (badge, GTK_ALIGN_CENTER);
  gtk_widget_set_valign (badge, GTK_ALIGN_CENTER);
  gtk_widget_set_valign (heading, GTK_ALIGN_CENTER);
  gtk_widget_set_valign (provider_box, GTK_ALIGN_CENTER);
  g_free (icon_name);

  gtk_box_pack_start (GTK_BOX (heading), badge, FALSE, FALSE, 0);
  gtk_box_pack_start (GTK_BOX (heading), title, FALSE, FALSE, 0);
  gtk_box_pack_start (GTK_BOX (provider_box), heading, FALSE, FALSE, 0);
  gtk_box_pack_start (GTK_BOX (provider_box), windows_box, FALSE, FALSE, 0);
  if (count == 0)
    {
      GtkWidget *missing = gtk_label_new ("N/D");
      gtk_widget_set_halign (missing, GTK_ALIGN_START);
      gtk_box_pack_start (GTK_BOX (windows_box), missing, FALSE, FALSE, 0);
    }
  else
    for (i = 0; i < count; i++)
      {
        const QuotaUsageWindow *window = quota_provider_usage_get_window (provider, i);
        const gchar *selected_model = settings_selected_model (settings, provider_id);
        const gchar *window_model = quota_usage_window_get_model (window);
        if (settings_window_visible (settings, provider_id, quota_usage_window_get_id (window)) &&
            (selected_model == NULL || selected_model[0] == '\0' ||
             g_strcmp0 (selected_model, window_model) == 0))
          append_window (windows_box, window, show_remaining);
      }
  g_object_set_data_full (G_OBJECT (provider_box), "quotabar-provider-id",
                          g_strdup (provider_id), g_free);
  return provider_box;
}

static void
render_snapshot (QuotaBarPlugin *state)
{
  GList *children = gtk_container_get_children (GTK_CONTAINER (state->root));
  GList *item;
  GtkOrientation orientation = xfce_panel_plugin_get_orientation (state->plugin);
  JsonParser *settings_parser = NULL;
  JsonObject *settings = settings_object (state, &settings_parser);
  gboolean configured_compact = settings != NULL && json_object_get_boolean_member (settings, "compact");
  gboolean show_remaining = settings != NULL && json_object_get_boolean_member (settings, "showRemaining");
  gboolean compact = settings != NULL ? configured_compact :
                     orientation == GTK_ORIENTATION_HORIZONTAL &&
                     xfce_panel_plugin_get_size (state->plugin) <= 32;
  JsonArray *provider_order = settings != NULL && json_object_has_member (settings, "providerOrder")
                                ? json_object_get_array_member (settings, "providerOrder") : NULL;
  guint i;

  state->has_rendered = TRUE;

  for (item = children; item != NULL; item = item->next)
    gtk_widget_destroy (GTK_WIDGET (item->data));
  g_list_free (children);
  state->status = gtk_label_new ("");
  gtk_orientable_set_orientation (GTK_ORIENTABLE (state->root), orientation);
  gtk_box_set_spacing (GTK_BOX (state->root), orientation == GTK_ORIENTATION_HORIZONTAL ? 8 : 2);
  gtk_box_pack_start (GTK_BOX (state->root), state->status, FALSE, FALSE, 0);
  if (state->snapshot == NULL)
    {
      gtk_label_set_text (GTK_LABEL (state->status), state->stale ? "stale" : "offline");
      gtk_widget_show_all (state->root);
      if (gtk_widget_get_visible (state->hover_popup) && state->pointer_inside)
        show_hover_popup (state);
      g_clear_object (&settings_parser);
      return;
    }

  gtk_label_set_text (GTK_LABEL (state->status), state->stale || snapshot_has_stale_provider (state->snapshot)
                                                        ? "!" : "");
  for (i = 0; i < G_N_ELEMENTS (provider_ids); i++)
    {
      const gchar *provider_id = provider_order != NULL && i < json_array_get_length (provider_order)
                                   ? json_array_get_string_element (provider_order, i) : provider_ids[i];
      const QuotaProviderUsage *provider;
      GtkWidget *provider_box;
      if (!settings_provider_visible (settings, provider_id))
        continue;
      provider = quota_usage_snapshot_get_provider (state->snapshot, provider_id);
      provider_box = render_provider (provider_id, provider, compact,
                                      show_remaining, settings,
                                      xfce_panel_plugin_get_size (state->plugin));
      gtk_box_pack_start (GTK_BOX (state->root), provider_box, FALSE, FALSE, 0);
    }
  gtk_widget_show_all (state->root);
  if (gtk_widget_get_visible (state->hover_popup) && state->pointer_inside)
    show_hover_popup (state);
  g_clear_object (&settings_parser);
}

static void
snapshot_received (QuotaIpcClient *client, QuotaUsageSnapshot *snapshot,
                  const GError *error, gpointer user_data)
{
  QuotaBarPlugin *state = user_data;
  gboolean changed = FALSE;
  (void) client;
  if (g_error_matches (error, G_IO_ERROR, G_IO_ERROR_PENDING))
    return;
  if (error != NULL || snapshot == NULL)
    {
      gboolean stale = state->snapshot != NULL;
      changed = state->stale != stale;
      state->stale = stale;
      quota_usage_snapshot_free (snapshot);
    }
  else
    {
      gboolean snapshot_stale = quota_usage_snapshot_is_stale (snapshot);
      changed = !quota_usage_snapshot_equal (state->snapshot, snapshot) ||
                state->stale != snapshot_stale;
      if (changed)
        {
          quota_usage_snapshot_free (state->snapshot);
          state->snapshot = snapshot;
        }
      else
        quota_usage_snapshot_free (snapshot);
      state->stale = snapshot_stale;
    }
  if (changed || !state->has_rendered)
    {
      g_clear_pointer (&state->hover_provider_id, g_free);
      render_snapshot (state);
    }
  quota_ipc_client_request_settings (state->ipc, settings_background_received, state);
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
      gboolean stale = state->snapshot != NULL;
      if (state->stale != stale)
        {
          state->stale = stale;
          render_snapshot (state);
        }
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

typedef struct
{
  gchar *provider;
  gchar *window_id;
  GtkWidget *visible;
} WindowPreference;

typedef struct
{
  QuotaBarPlugin *state;
  GtkWidget *dialog;
  GtkWidget *visible[3];
  GtkWidget *order[3];
  GtkWidget *model[3];
  GtkWidget *compact;
  GtkWidget *remaining;
  GtkWidget *interval;
  GPtrArray *windows;
} PreferencesDialog;

static void
window_preference_free (gpointer data)
{
  WindowPreference *preference = data;
  g_free (preference->provider);
  g_free (preference->window_id);
  g_free (preference);
}

static gboolean
setting_provider_visible (JsonObject *settings, const gchar *provider_id)
{
  JsonArray *providers;
  guint i;
  if (settings == NULL || !json_object_has_member (settings, "visibleProviders"))
    return TRUE;
  providers = json_object_get_array_member (settings, "visibleProviders");
  for (i = 0; i < json_array_get_length (providers); i++)
    if (g_strcmp0 (json_array_get_string_element (providers, i), provider_id) == 0)
      return TRUE;
  return FALSE;
}

static guint
setting_provider_position (JsonObject *settings, const gchar *provider_id)
{
  JsonArray *providers;
  guint i;
  if (settings == NULL || !json_object_has_member (settings, "providerOrder"))
    return 1;
  providers = json_object_get_array_member (settings, "providerOrder");
  for (i = 0; i < json_array_get_length (providers); i++)
    if (g_strcmp0 (json_array_get_string_element (providers, i), provider_id) == 0)
      return i + 1;
  return 1;
}

static const gchar *
setting_model_for_provider (JsonObject *settings, const gchar *provider_id)
{
  JsonArray *models;
  guint i;
  if (settings == NULL || !json_object_has_member (settings, "selectedModels"))
    return "";
  models = json_object_get_array_member (settings, "selectedModels");
  for (i = 0; i < json_array_get_length (models); i++)
    {
      JsonObject *model = json_array_get_object_element (models, i);
      if (g_strcmp0 (json_object_get_string_member (model, "provider"), provider_id) == 0)
        return json_object_get_string_member (model, "model");
    }
  return "";
}

static gboolean
setting_window_visible (JsonObject *settings, const gchar *provider_id, const gchar *window_id)
{
  JsonArray *windows;
  guint i;
  if (settings == NULL || !json_object_has_member (settings, "visibleWindows"))
    return TRUE;
  windows = json_object_get_array_member (settings, "visibleWindows");
  for (i = 0; i < json_array_get_length (windows); i++)
    {
      JsonObject *window = json_array_get_object_element (windows, i);
      if (g_strcmp0 (json_object_get_string_member (window, "provider"), provider_id) == 0 &&
          g_strcmp0 (json_object_get_string_member (window, "windowId"), window_id) == 0)
        return json_object_get_boolean_member (window, "visible");
    }
  return TRUE;
}

static void
settings_saved (QuotaIpcClient *client, const gchar *settings_json,
                const GError *error, gpointer user_data)
{
  QuotaBarPlugin *state = user_data;
  (void) client;
  if (error != NULL || settings_json == NULL)
    {
      GtkWidget *message = gtk_message_dialog_new (NULL, GTK_DIALOG_DESTROY_WITH_PARENT,
                                                   GTK_MESSAGE_WARNING, GTK_BUTTONS_CLOSE,
                                                   "Não foi possível salvar as preferências compartilhadas.");
      g_signal_connect_swapped (message, "response", G_CALLBACK (gtk_widget_destroy), message);
      gtk_widget_show (message);
      return;
    }
  if (!quota_panel_settings_equal (state->settings_json, settings_json))
    {
      g_free (state->settings_json);
      state->settings_json = g_strdup (settings_json);
      render_snapshot (state);
    }
}

static void
preferences_response (GtkDialog *dialog, gint response, gpointer user_data)
{
  PreferencesDialog *preferences = user_data;
  JsonBuilder *builder;
  JsonGenerator *generator;
  JsonNode *root;
  gchar *patch_json;
  guint rank;
  gboolean seen[3] = { FALSE, FALSE, FALSE };
  guint i;
  if (response != GTK_RESPONSE_ACCEPT)
    {
      gtk_widget_destroy (GTK_WIDGET (dialog));
      return;
    }

  for (i = 0; i < G_N_ELEMENTS (provider_ids); i++)
    {
      gint order = gtk_spin_button_get_value_as_int (GTK_SPIN_BUTTON (preferences->order[i]));
      if (order < 1 || order > 3 || seen[order - 1])
        {
          GtkWidget *message = gtk_message_dialog_new (GTK_WINDOW (dialog), GTK_DIALOG_DESTROY_WITH_PARENT,
                                                       GTK_MESSAGE_WARNING, GTK_BUTTONS_CLOSE,
                                                       "A ordem dos provedores precisa usar as posições 1, 2 e 3 uma vez cada.");
          g_signal_connect_swapped (message, "response", G_CALLBACK (gtk_widget_destroy), message);
          gtk_widget_show (message);
          return;
        }
      seen[order - 1] = TRUE;
    }

  builder = json_builder_new ();
  json_builder_begin_object (builder);
  json_builder_set_member_name (builder, "providerOrder");
  json_builder_begin_array (builder);
  for (rank = 1; rank <= 3; rank++)
    for (i = 0; i < G_N_ELEMENTS (provider_ids); i++)
      if (gtk_spin_button_get_value_as_int (GTK_SPIN_BUTTON (preferences->order[i])) == (gint) rank)
        json_builder_add_string_value (builder, provider_ids[i]);
  json_builder_end_array (builder);
  json_builder_set_member_name (builder, "visibleProviders");
  json_builder_begin_array (builder);
  for (rank = 1; rank <= 3; rank++)
    for (i = 0; i < G_N_ELEMENTS (provider_ids); i++)
      if (gtk_spin_button_get_value_as_int (GTK_SPIN_BUTTON (preferences->order[i])) == (gint) rank &&
          gtk_toggle_button_get_active (GTK_TOGGLE_BUTTON (preferences->visible[i])))
        json_builder_add_string_value (builder, provider_ids[i]);
  json_builder_end_array (builder);
  json_builder_set_member_name (builder, "visibleWindows");
  json_builder_begin_array (builder);
  for (i = 0; i < preferences->windows->len; i++)
    {
      WindowPreference *window = g_ptr_array_index (preferences->windows, i);
      json_builder_begin_object (builder);
      json_builder_set_member_name (builder, "provider");
      json_builder_add_string_value (builder, window->provider);
      json_builder_set_member_name (builder, "windowId");
      json_builder_add_string_value (builder, window->window_id);
      json_builder_set_member_name (builder, "visible");
      json_builder_add_boolean_value (builder,
                                      gtk_toggle_button_get_active (GTK_TOGGLE_BUTTON (window->visible)));
      json_builder_end_object (builder);
    }
  json_builder_end_array (builder);
  json_builder_set_member_name (builder, "selectedModels");
  json_builder_begin_array (builder);
  for (i = 0; i < G_N_ELEMENTS (provider_ids); i++)
    {
      gchar *model = gtk_combo_box_text_get_active_text (GTK_COMBO_BOX_TEXT (preferences->model[i]));
      if (model == NULL || g_str_equal (model, "Qualquer modelo"))
        {
          g_free (model);
          continue;
        }
      if (model[0] == '\0')
        {
          g_free (model);
        continue;
        }
      json_builder_begin_object (builder);
      json_builder_set_member_name (builder, "provider");
      json_builder_add_string_value (builder, provider_ids[i]);
      json_builder_set_member_name (builder, "model");
      json_builder_add_string_value (builder, model);
      json_builder_end_object (builder);
      g_free (model);
    }
  json_builder_end_array (builder);
  json_builder_set_member_name (builder, "compact");
  json_builder_add_boolean_value (builder,
                                  gtk_toggle_button_get_active (GTK_TOGGLE_BUTTON (preferences->compact)));
  json_builder_set_member_name (builder, "showRemaining");
  json_builder_add_boolean_value (builder,
                                  gtk_toggle_button_get_active (GTK_TOGGLE_BUTTON (preferences->remaining)));
  json_builder_set_member_name (builder, "refreshIntervalSeconds");
  json_builder_add_int_value (builder,
                              gtk_spin_button_get_value_as_int (GTK_SPIN_BUTTON (preferences->interval)));
  json_builder_end_object (builder);
  root = json_builder_get_root (builder);
  generator = json_generator_new ();
  json_generator_set_root (generator, root);
  patch_json = json_generator_to_data (generator, NULL);
  quota_ipc_client_update_settings (preferences->state->ipc, patch_json, settings_saved, preferences->state);
  g_free (patch_json);
  json_node_free (root);
  g_object_unref (generator);
  g_object_unref (builder);
  gtk_widget_destroy (GTK_WIDGET (dialog));
}

static void
preferences_dialog_destroyed (GtkWidget *dialog, gpointer user_data)
{
  PreferencesDialog *preferences = user_data;
  (void) dialog;
  g_ptr_array_unref (preferences->windows);
  g_free (preferences);
}

static void
show_preferences_dialog (QuotaBarPlugin *state)
{
  PreferencesDialog *preferences = g_new0 (PreferencesDialog, 1);
  JsonParser *parser = NULL;
  JsonObject *settings = settings_object (state, &parser);
  GtkWidget *content;
  GtkWidget *grid;
  guint i;
  preferences->state = state;
  preferences->windows = g_ptr_array_new_with_free_func (window_preference_free);
  preferences->dialog = gtk_dialog_new_with_buttons ("QuotaBar — Propriedades", NULL,
                                                       GTK_DIALOG_DESTROY_WITH_PARENT,
                                                       "Cancelar", GTK_RESPONSE_CANCEL,
                                                       "Salvar", GTK_RESPONSE_ACCEPT, NULL);
  gtk_window_set_default_size (GTK_WINDOW (preferences->dialog), 480, 520);
  content = gtk_dialog_get_content_area (GTK_DIALOG (preferences->dialog));
  grid = gtk_grid_new ();
  gtk_grid_set_row_spacing (GTK_GRID (grid), 6);
  gtk_grid_set_column_spacing (GTK_GRID (grid), 10);
  gtk_container_set_border_width (GTK_CONTAINER (grid), 12);
  gtk_box_pack_start (GTK_BOX (content), grid, TRUE, TRUE, 0);

  for (i = 0; i < G_N_ELEMENTS (provider_ids); i++)
    {
      GtkWidget *name = gtk_label_new (quota_panel_provider_name (provider_ids[i]));
      gchar *order_text = g_strdup_printf ("Ordem de %s", quota_panel_provider_name (provider_ids[i]));
      preferences->visible[i] = gtk_check_button_new_with_label ("Exibir");
      preferences->order[i] = gtk_spin_button_new_with_range (1, 3, 1);
      preferences->model[i] = gtk_combo_box_text_new ();
      gtk_toggle_button_set_active (GTK_TOGGLE_BUTTON (preferences->visible[i]),
                                    setting_provider_visible (settings, provider_ids[i]));
      gtk_spin_button_set_value (GTK_SPIN_BUTTON (preferences->order[i]),
                                 setting_provider_position (settings, provider_ids[i]));
      gtk_combo_box_text_append_text (GTK_COMBO_BOX_TEXT (preferences->model[i]), "Qualquer modelo");
      {
        const QuotaProviderUsage *provider = quota_usage_snapshot_get_provider (state->snapshot, provider_ids[i]);
        const gchar *selected_model = setting_model_for_provider (settings, provider_ids[i]);
        gboolean selected_found = selected_model[0] == '\0';
        guint j;
        gint selected_index = 0;
        for (j = 0; provider != NULL && j < quota_provider_usage_get_window_count (provider); j++)
          {
            const gchar *model = quota_usage_window_get_model (quota_provider_usage_get_window (provider, j));
            guint k;
            gboolean already_added = FALSE;
            if (model == NULL || model[0] == '\0')
              continue;
            for (k = 0; k < j; k++)
              if (g_strcmp0 (model, quota_usage_window_get_model (quota_provider_usage_get_window (provider, k))) == 0)
                already_added = TRUE;
            if (already_added)
              continue;
            gtk_combo_box_text_append_text (GTK_COMBO_BOX_TEXT (preferences->model[i]), model);
            if (g_strcmp0 (model, selected_model) == 0)
              {
                selected_index = (gint) gtk_tree_model_iter_n_children (
                    gtk_combo_box_get_model (GTK_COMBO_BOX (preferences->model[i])), NULL) - 1;
                selected_found = TRUE;
              }
          }
        if (!selected_found)
          {
            gtk_combo_box_text_append_text (GTK_COMBO_BOX_TEXT (preferences->model[i]), selected_model);
            selected_index = gtk_tree_model_iter_n_children (
                gtk_combo_box_get_model (GTK_COMBO_BOX (preferences->model[i])), NULL) - 1;
          }
        gtk_combo_box_set_active (GTK_COMBO_BOX (preferences->model[i]), selected_index);
      }
      gtk_grid_attach (GTK_GRID (grid), name, 0, (gint) i, 1, 1);
      gtk_grid_attach (GTK_GRID (grid), preferences->visible[i], 1, (gint) i, 1, 1);
      gtk_grid_attach (GTK_GRID (grid), gtk_label_new (order_text), 2, (gint) i, 1, 1);
      gtk_grid_attach (GTK_GRID (grid), preferences->order[i], 3, (gint) i, 1, 1);
      g_free (order_text);
      gtk_grid_attach (GTK_GRID (grid), gtk_label_new ("Modelo"), 4, (gint) i, 1, 1);
      gtk_grid_attach (GTK_GRID (grid), preferences->model[i], 5, (gint) i, 1, 1);
    }

  preferences->compact = gtk_check_button_new_with_label ("Modo compacto");
  preferences->remaining = gtk_check_button_new_with_label ("Mostrar percentual restante");
  preferences->interval = gtk_spin_button_new_with_range (60, 3600, 60);
  gtk_toggle_button_set_active (GTK_TOGGLE_BUTTON (preferences->compact),
                                settings != NULL && json_object_get_boolean_member (settings, "compact"));
  gtk_toggle_button_set_active (GTK_TOGGLE_BUTTON (preferences->remaining),
                                settings != NULL && json_object_get_boolean_member (settings, "showRemaining"));
  gtk_spin_button_set_value (GTK_SPIN_BUTTON (preferences->interval),
                             settings != NULL ? json_object_get_int_member (settings, "refreshIntervalSeconds") : 300);
  gtk_grid_attach (GTK_GRID (grid), preferences->compact, 0, 3, 3, 1);
  gtk_grid_attach (GTK_GRID (grid), preferences->remaining, 3, 3, 3, 1);
  gtk_grid_attach (GTK_GRID (grid), gtk_label_new ("Atualização (segundos)"), 0, 4, 3, 1);
  gtk_grid_attach (GTK_GRID (grid), preferences->interval, 3, 4, 1, 1);

  {
    gint row = 5;
    for (i = 0; i < G_N_ELEMENTS (provider_ids); i++)
      {
        const QuotaProviderUsage *provider = quota_usage_snapshot_get_provider (state->snapshot, provider_ids[i]);
        guint j;
        for (j = 0; provider != NULL && j < quota_provider_usage_get_window_count (provider); j++)
          {
            const QuotaUsageWindow *window = quota_provider_usage_get_window (provider, j);
            WindowPreference *preference = g_new0 (WindowPreference, 1);
            gchar *label = g_strdup_printf ("%s · %s", quota_panel_provider_name (provider_ids[i]),
                                            quota_usage_window_get_label (window));
            GtkWidget *check = gtk_check_button_new_with_label (label);
            preference->provider = g_strdup (provider_ids[i]);
            preference->window_id = g_strdup (quota_usage_window_get_id (window));
            preference->visible = check;
            gtk_toggle_button_set_active (GTK_TOGGLE_BUTTON (check),
                                          setting_window_visible (settings, provider_ids[i], preference->window_id));
            gtk_grid_attach (GTK_GRID (grid), check, 0, row++, 6, 1);
            g_ptr_array_add (preferences->windows, preference);
            g_free (label);
          }
      }
    if (preferences->windows->len == 0)
      gtk_grid_attach (GTK_GRID (grid), gtk_label_new ("As janelas de cota aparecerão aqui quando houver dados."),
                       0, row, 6, 1);
  }
  g_clear_object (&parser);
  g_signal_connect (preferences->dialog, "response", G_CALLBACK (preferences_response), preferences);
  g_signal_connect (preferences->dialog, "destroy", G_CALLBACK (preferences_dialog_destroyed), preferences);
  xfce_panel_plugin_take_window (state->plugin, GTK_WINDOW (preferences->dialog));
  gtk_widget_show_all (preferences->dialog);
}

static void
settings_received (QuotaIpcClient *client, const gchar *settings_json,
                   const GError *error, gpointer user_data)
{
  QuotaBarPlugin *state = user_data;
  (void) client;
  if (error != NULL || settings_json == NULL)
    {
      GtkWidget *message = gtk_message_dialog_new (NULL, GTK_DIALOG_DESTROY_WITH_PARENT,
                                                   GTK_MESSAGE_WARNING, GTK_BUTTONS_CLOSE,
                                                   "Não foi possível carregar as preferências do daemon.");
      g_signal_connect_swapped (message, "response", G_CALLBACK (gtk_widget_destroy), message);
      gtk_widget_show (message);
      return;
    }
  if (!quota_panel_settings_equal (state->settings_json, settings_json))
    {
      g_free (state->settings_json);
      state->settings_json = g_strdup (settings_json);
      render_snapshot (state);
    }
  show_preferences_dialog (state);
}

static void
settings_background_received (QuotaIpcClient *client, const gchar *settings_json,
                              const GError *error, gpointer user_data)
{
  QuotaBarPlugin *state = user_data;
  (void) client;
  if (error != NULL || settings_json == NULL)
    return;
  if (!quota_panel_settings_equal (state->settings_json, settings_json))
    {
      g_free (state->settings_json);
      state->settings_json = g_strdup (settings_json);
      render_snapshot (state);
    }
}

static void
on_properties (XfcePanelPlugin *plugin, gpointer user_data)
{
  QuotaBarPlugin *state = user_data;
  (void) plugin;
  quota_ipc_client_request_settings (state->ipc, settings_received, state);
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
  render_snapshot (state);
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
  if (state->hover_source != 0)
    g_source_remove (state->hover_source);
  quota_ipc_client_cancel (state->ipc);
  g_clear_object (&state->ipc);
  gtk_widget_destroy (state->hover_popup);
  g_free (state->hover_provider_id);
  if (state->css_provider != NULL && state->screen != NULL)
    gtk_style_context_remove_provider_for_screen (state->screen, GTK_STYLE_PROVIDER (state->css_provider));
  g_clear_object (&state->css_provider);
  quota_usage_snapshot_free (state->snapshot);
  g_free (state->settings_json);
  g_free (state);
}

G_MODULE_EXPORT void
quotabar_plugin_init (XfcePanelPlugin *plugin)
{
  QuotaBarPlugin *state = g_new0 (QuotaBarPlugin, 1);
  GtkWidget *event_box;
  GtkWidget *refresh_item = gtk_menu_item_new_with_label ("Atualizar agora");
  GtkWidget *properties_item = gtk_menu_item_new_with_label ("Propriedades");
  GtkWidget *dashboard_item = gtk_menu_item_new ();
  GtkWidget *dashboard_content = gtk_box_new (GTK_ORIENTATION_HORIZONTAL, 6);
  GtkWidget *dashboard_label = gtk_label_new ("Abrir dashboard");
  GtkWidget *dashboard_icon = gtk_image_new_from_icon_name ("quotabar", GTK_ICON_SIZE_MENU);

  gtk_image_set_pixel_size (GTK_IMAGE (dashboard_icon), 16);
  gtk_box_pack_start (GTK_BOX (dashboard_content), dashboard_icon, FALSE, FALSE, 0);
  gtk_box_pack_start (GTK_BOX (dashboard_content), dashboard_label, FALSE, FALSE, 0);
  gtk_container_add (GTK_CONTAINER (dashboard_item), dashboard_content);
  gtk_widget_show (dashboard_icon);
  gtk_widget_show (dashboard_label);
  gtk_widget_show (dashboard_content);

  state->plugin = plugin;
  event_box = gtk_event_box_new ();
  state->event_box = event_box;
  gtk_event_box_set_visible_window (GTK_EVENT_BOX (event_box), FALSE);
  gtk_event_box_set_above_child (GTK_EVENT_BOX (event_box), TRUE);
  gtk_widget_add_events (event_box, GDK_ENTER_NOTIFY_MASK | GDK_LEAVE_NOTIFY_MASK |
                                    GDK_POINTER_MOTION_MASK);
  g_signal_connect (event_box, "enter-notify-event", G_CALLBACK (on_hover_enter), state);
  g_signal_connect (event_box, "motion-notify-event", G_CALLBACK (on_hover_motion), state);
  g_signal_connect (event_box, "leave-notify-event", G_CALLBACK (on_hover_leave), state);
  state->hover_popup = gtk_window_new (GTK_WINDOW_POPUP);
  gtk_window_set_type_hint (GTK_WINDOW (state->hover_popup), GDK_WINDOW_TYPE_HINT_TOOLTIP);
  gtk_window_set_decorated (GTK_WINDOW (state->hover_popup), FALSE);
  gtk_window_set_accept_focus (GTK_WINDOW (state->hover_popup), FALSE);
  gtk_window_set_skip_taskbar_hint (GTK_WINDOW (state->hover_popup), TRUE);
  gtk_style_context_add_class (gtk_widget_get_style_context (state->hover_popup),
                               "quotabar-tip-popup");
  state->root = gtk_box_new (xfce_panel_plugin_get_orientation (plugin), 4);
  gtk_style_context_add_class (gtk_widget_get_style_context (state->root), "quotabar-panel");
  state->status = gtk_label_new ("…");
  state->ipc = quota_ipc_client_new ();
  {
    state->css_provider = gtk_css_provider_new ();
    state->screen = gtk_widget_get_screen (state->root);
    GError *css_error = NULL;
    gtk_css_provider_load_from_data (state->css_provider,
      ".quotabar-panel label { font-size: 10px; }"
      "progressbar.usage-low progress { background-color: #9ccfd8; }"
      "progressbar.usage-medium progress { background-color: #f6c177; }"
      "progressbar.usage-high progress { background-color: #eb6f92; }"
      ".quotabar-tip-popup { background: #191724; border: 1px solid #403d52; border-radius: 13px; }"
      ".quotabar-tip { background: #191724; color: #e0def4; padding: 14px; min-width: 540px; }"
      ".quotabar-tip-title { color: #e0def4; font-size: 20px; font-weight: bold; }"
      ".quotabar-tip-period { color: #e0def4; font-size: 15px; font-weight: bold; }"
      ".quotabar-tip-connected { color: #9ce8c9; background: #21483f; border: 1px solid #52957b; border-radius: 14px; padding: 3px 9px; font-weight: bold; }"
      ".quotabar-tip-warning { color: #f6c177; background: #483a2e; border-radius: 14px; padding: 3px 9px; font-weight: bold; }"
      ".quotabar-tip-muted { color: #bdb8d3; }"
      ".quotabar-tip-reset { color: #c4a7e7; }"
      ".quotabar-tip-used { color: #9ccfd8; font-weight: bold; }"
      ".quotabar-tip-card { background: #26233a; border: 1px solid #49455e; border-radius: 9px; padding: 13px; }"
      ".quotabar-tip-icon { background: #302d42; border-radius: 9px; padding: 7px; }"
      ".quotabar-tip-period-icon { color: #c4a7e7; }"
      ".quotabar-tip-card separator { background: #49455e; min-width: 1px; }"
      ".quotabar-tip progressbar trough { background: #403d52; min-height: 7px; border-radius: 7px; }"
      ".quotabar-tip progressbar progress { border-radius: 7px; }",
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
