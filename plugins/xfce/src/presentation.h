#ifndef QUOTABAR_PRESENTATION_H
#define QUOTABAR_PRESENTATION_H

#include "usage-model.h"

G_BEGIN_DECLS

typedef struct
{
  const gchar *period_mark;
  const gchar *usage_class;
  gboolean show_bar;
  gdouble fraction;
  gchar *percent_text;
} QuotaPanelWindowDisplay;

const gchar *quota_panel_provider_name (const gchar *provider);
const gchar *quota_panel_provider_mark (const gchar *provider);
const gchar *quota_panel_window_mark (const gchar *period, const gchar *label);
const gchar *quota_panel_usage_color_class (gdouble used_percent);
void quota_panel_window_display_init (QuotaPanelWindowDisplay *display,
                                     const QuotaUsageWindow *window);
void quota_panel_window_display_init_for_mode (QuotaPanelWindowDisplay *display,
                                               const QuotaUsageWindow *window,
                                               gboolean show_remaining);
void quota_panel_window_display_clear (QuotaPanelWindowDisplay *display);
gchar *quota_panel_provider_tooltip (const QuotaProviderUsage *provider,
                                     gboolean stale);
gboolean quota_panel_settings_equal (const gchar *a, const gchar *b);

G_END_DECLS

#endif
