#include "../plugins/xfce/src/plugin.c"

static gboolean
has_label (GtkWidget *widget, const gchar *text)
{
  GList *children, *item;
  gboolean found = FALSE;
  if (GTK_IS_LABEL (widget) && g_strcmp0 (gtk_label_get_text (GTK_LABEL (widget)), text) == 0)
    return TRUE;
  if (!GTK_IS_CONTAINER (widget))
    return FALSE;
  children = gtk_container_get_children (GTK_CONTAINER (widget));
  for (item = children; item != NULL && !found; item = item->next)
    found = has_label (GTK_WIDGET (item->data), text);
  g_list_free (children);
  return found;
}

static void
test_manual_refresh_failure_updates_open_hover (void)
{
  QuotaBarPlugin state = { 0 };
  GtkWidget *window;
  gchar *json;
  GError *error = NULL;

  if (!gtk_init_check (NULL, NULL))
    {
      g_test_skip ("GTK display unavailable");
      return;
    }
  json = g_strdup ("{\"version\":1,\"id\":\"test\",\"result\":{\"stale\":false,\"providers\":[{\"provider\":\"codex\",\"source\":\"cli\",\"status\":\"available\",\"windows\":[]}]}}");
  state.snapshot = quota_usage_snapshot_parse (json, &error);
  g_assert_no_error (error);
  g_assert_nonnull (state.snapshot);
  g_free (json);

  state.plugin = g_object_new (XFCE_TYPE_PANEL_PLUGIN, NULL);
  g_object_ref_sink (state.plugin);
  state.event_box = gtk_event_box_new ();
  state.root = gtk_box_new (GTK_ORIENTATION_HORIZONTAL, 4);
  state.hover_popup = gtk_window_new (GTK_WINDOW_POPUP);
  window = gtk_window_new (GTK_WINDOW_TOPLEVEL);
  gtk_container_add (GTK_CONTAINER (state.event_box), state.root);
  gtk_container_add (GTK_CONTAINER (window), state.event_box);
  gtk_widget_show_all (window);
  render_snapshot (&state);
  state.pointer_inside = TRUE;
  state.hover_x = 1;
  state.hover_y = 1;
  show_hover_popup (&state);
  g_assert_true (has_label (state.hover_popup, "●  Conectado"));

  error = g_error_new_literal (G_IO_ERROR, G_IO_ERROR_FAILED, "refresh failed");
  refresh_received (NULL, NULL, error, &state);
  g_assert_true (gtk_widget_get_visible (state.hover_popup));
  g_assert_true (has_label (state.hover_popup, "●  Dados desatualizados"));
  g_assert_false (has_label (state.hover_popup, "●  Conectado"));

  g_clear_error (&error);
  gtk_widget_destroy (state.hover_popup);
  gtk_widget_destroy (window);
  g_object_unref (state.plugin);
  quota_usage_snapshot_free (state.snapshot);
  g_free (state.hover_provider_id);
}

int
main (int argc, char **argv)
{
  g_test_init (&argc, &argv, NULL);
  g_test_add_func ("/quotabar/panel/manual-refresh/hover-stale", test_manual_refresh_failure_updates_open_hover);
  return g_test_run ();
}
