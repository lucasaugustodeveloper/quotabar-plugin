#include "tooltip.h"
#include "presentation.h"

static GtkWidget *
label_new (const gchar *text, const gchar *style)
{
  GtkWidget *label = gtk_label_new (text);
  gtk_label_set_xalign (GTK_LABEL (label), 0.0f);
  if (style != NULL)
    gtk_style_context_add_class (gtk_widget_get_style_context (label), style);
  return label;
}

static const gchar *
window_name (const QuotaUsageWindow *window)
{
  const gchar *period = quota_usage_window_get_period (window);
  if (g_strcmp0 (period, "session") == 0)
    return "Session";
  if (g_strcmp0 (period, "weekly") == 0)
    return "Weekly";
  if (g_strcmp0 (period, "daily") == 0)
    return "Daily";
  if (g_strcmp0 (period, "monthly") == 0)
    return "Monthly";
  return quota_usage_window_get_label (window) == NULL ? "Período" :
         quota_usage_window_get_label (window);
}

static gchar *
reset_text (const gchar *timestamp)
{
  GDateTime *when;
  GDateTime *local;
  gchar *formatted;
  if (timestamp == NULL)
    return g_strdup ("N/D");
  when = g_date_time_new_from_iso8601 (timestamp, NULL);
  if (when == NULL)
    return g_strdup ("N/D");
  local = g_date_time_to_local (when);
  formatted = g_date_time_format (local, "%d/%m/%Y às %H:%M");
  g_date_time_unref (local);
  g_date_time_unref (when);
  return formatted;
}

static GtkWidget *
window_card (const QuotaUsageWindow *window)
{
  GtkWidget *card = gtk_box_new (GTK_ORIENTATION_HORIZONTAL, 18);
  GtkWidget *period = gtk_box_new (GTK_ORIENTATION_HORIZONTAL, 9);
  const gchar *period_id = quota_usage_window_get_period (window);
  const gchar *period_icon = g_strcmp0 (period_id, "weekly") == 0 ||
                             g_strcmp0 (period_id, "daily") == 0 ||
                             g_strcmp0 (period_id, "monthly") == 0 ?
                             "x-office-calendar-symbolic" : "view-list-symbolic";
  GtkWidget *symbol = gtk_image_new_from_icon_name (period_icon, GTK_ICON_SIZE_MENU);
  GtkWidget *name = label_new (window_name (window), "quotabar-tip-period");
  GtkWidget *details = gtk_box_new (GTK_ORIENTATION_VERTICAL, 8);
  GtkWidget *numbers = gtk_box_new (GTK_ORIENTATION_HORIZONTAL, 12);
  GtkWidget *bar = gtk_progress_bar_new ();
  GtkWidget *reset = gtk_box_new (GTK_ORIENTATION_VERTICAL, 4);
  GtkWidget *separator = gtk_separator_new (GTK_ORIENTATION_VERTICAL);
  GtkWidget *reset_title = label_new ("⟳  Reset em:", "quotabar-tip-muted");
  gchar *reset_value = reset_text (quota_usage_window_get_resets_at (window));
  GtkWidget *reset_label = label_new (reset_value, "quotabar-tip-reset");
  gdouble used;
  gdouble remaining;
  gboolean has_used = quota_usage_window_get_percent (window, FALSE, &used);
  gboolean has_remaining = quota_usage_window_get_percent (window, TRUE, &remaining);
  gchar *used_text = has_used ? g_strdup_printf ("%.0f%% usado", used) : g_strdup ("Uso N/D");
  gchar *remaining_text = has_remaining ? g_strdup_printf ("%.0f%% restante", remaining) :
                            g_strdup ("Restante N/D");
  GtkWidget *used_label = label_new (used_text, "quotabar-tip-used");
  GtkWidget *remaining_label = label_new (remaining_text, "quotabar-tip-muted");

  gtk_style_context_add_class (gtk_widget_get_style_context (card), "quotabar-tip-card");
  gtk_style_context_add_class (gtk_widget_get_style_context (period), "quotabar-tip-period-icon");
  gtk_box_pack_start (GTK_BOX (period), symbol, FALSE, FALSE, 0);
  gtk_box_pack_start (GTK_BOX (period), name, FALSE, FALSE, 0);
  gtk_widget_set_size_request (period, 125, -1);
  gtk_widget_set_size_request (details, 220, -1);
  gtk_widget_set_size_request (reset, 175, -1);
  gtk_widget_set_valign (period, GTK_ALIGN_CENTER);
  gtk_widget_set_valign (reset, GTK_ALIGN_CENTER);
  gtk_box_pack_start (GTK_BOX (card), period, FALSE, FALSE, 0);
  gtk_box_pack_start (GTK_BOX (card), details, TRUE, TRUE, 0);
  gtk_box_pack_start (GTK_BOX (card), separator, FALSE, FALSE, 0);
  gtk_box_pack_start (GTK_BOX (card), reset, FALSE, FALSE, 0);
  gtk_box_pack_start (GTK_BOX (numbers), used_label, TRUE, TRUE, 0);
  gtk_box_pack_start (GTK_BOX (numbers), remaining_label, FALSE, FALSE, 0);
  gtk_box_pack_start (GTK_BOX (details), numbers, FALSE, FALSE, 0);
  if (has_used)
    {
      gtk_progress_bar_set_fraction (GTK_PROGRESS_BAR (bar), used / 100.0);
      gtk_style_context_add_class (gtk_widget_get_style_context (bar),
                                   quota_panel_usage_color_class (used));
    }
  gtk_box_pack_start (GTK_BOX (details), bar, FALSE, FALSE, 0);
  gtk_box_pack_start (GTK_BOX (reset), reset_title, FALSE, FALSE, 0);
  gtk_box_pack_start (GTK_BOX (reset), reset_label, FALSE, FALSE, 0);
  g_free (reset_value);
  g_free (used_text);
  g_free (remaining_text);
  return card;
}

GtkWidget *
quota_tooltip_create (const gchar *provider_id, const QuotaProviderUsage *provider,
                      gboolean stale)
{
  GtkWidget *outer = gtk_box_new (GTK_ORIENTATION_VERTICAL, 16);
  GtkWidget *header = gtk_box_new (GTK_ORIENTATION_HORIZONTAL, 12);
  GtkWidget *icon;
  GtkWidget *heading = gtk_box_new (GTK_ORIENTATION_VERTICAL, 5);
  GtkWidget *title;
  GtkWidget *status;
  const gchar *provider_name = quota_panel_provider_name (provider_id);
  const gchar *source = provider == NULL ? NULL : quota_provider_usage_get_source (provider);
  const gchar *state = provider == NULL ? NULL : quota_provider_usage_get_status (provider);
  gboolean connected = provider != NULL && !stale && g_strcmp0 (state, "available") == 0;
  const gchar *status_text = connected ? "●  Conectado" :
                             stale || g_strcmp0 (state, "error") == 0 ? "●  Dados desatualizados" :
                             g_strcmp0 (state, "authentication_required") == 0 ? "●  Autenticação expirada" :
                             "●  Indisponível";
  gchar *title_text = g_strcmp0 (provider_id, "codex") == 0 ?
                      g_strdup ("OpenAI (Codex)") : g_strdup (provider_name);
  gchar *icon_name = g_strdup_printf ("quotabar-%s", provider_id);
  guint i;

  gtk_style_context_add_class (gtk_widget_get_style_context (outer), "quotabar-tip");
  icon = gtk_image_new_from_icon_name (icon_name, GTK_ICON_SIZE_DIALOG);
  gtk_image_set_pixel_size (GTK_IMAGE (icon), 36);
  gtk_style_context_add_class (gtk_widget_get_style_context (icon), "quotabar-tip-icon");
  title = label_new (title_text, "quotabar-tip-title");
  status = label_new (status_text, connected ? "quotabar-tip-connected" : "quotabar-tip-warning");
  gtk_box_pack_start (GTK_BOX (heading), title, FALSE, FALSE, 0);
  gtk_box_pack_start (GTK_BOX (heading), status, FALSE, FALSE, 0);
  gtk_box_pack_start (GTK_BOX (header), icon, FALSE, FALSE, 0);
  gtk_box_pack_start (GTK_BOX (header), heading, FALSE, FALSE, 0);
  gtk_box_pack_start (GTK_BOX (outer), header, FALSE, FALSE, 0);
  if (provider == NULL || quota_provider_usage_get_window_count (provider) == 0)
    gtk_box_pack_start (GTK_BOX (outer), label_new ("Sem dados disponíveis · N/D", "quotabar-tip-muted"),
                        FALSE, FALSE, 0);
  else
    for (i = 0; i < quota_provider_usage_get_window_count (provider); i++)
      gtk_box_pack_start (GTK_BOX (outer), window_card (quota_provider_usage_get_window (provider, i)),
                          FALSE, FALSE, 0);
  if (source != NULL)
    {
      gchar *footer = g_strdup_printf ("Fonte: %s  ·  Atualizado: %s", source,
                                       quota_provider_usage_get_updated_at (provider) == NULL ? "N/D" :
                                       quota_provider_usage_get_updated_at (provider));
      gtk_box_pack_start (GTK_BOX (outer), label_new (footer, "quotabar-tip-muted"), FALSE, FALSE, 0);
      g_free (footer);
    }
  g_free (title_text);
  g_free (icon_name);
  gtk_widget_show_all (outer);
  return outer;
}
