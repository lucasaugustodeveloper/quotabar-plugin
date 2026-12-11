#ifndef QUOTABAR_USAGE_MODEL_H
#define QUOTABAR_USAGE_MODEL_H

#include <glib.h>

G_BEGIN_DECLS

typedef enum
{
  QUOTA_USAGE_MODEL_ERROR_INVALID_DATA
} QuotaUsageModelError;

#define QUOTA_USAGE_MODEL_ERROR (quota_usage_model_error_quark ())
GQuark quota_usage_model_error_quark (void);

typedef struct _QuotaUsageSnapshot QuotaUsageSnapshot;
typedef struct _QuotaProviderUsage QuotaProviderUsage;
typedef struct _QuotaUsageWindow QuotaUsageWindow;

QuotaUsageSnapshot *quota_usage_snapshot_parse (const gchar *json, GError **error);
void quota_usage_snapshot_free (QuotaUsageSnapshot *snapshot);
guint quota_usage_snapshot_get_provider_count (const QuotaUsageSnapshot *snapshot);
const QuotaProviderUsage *quota_usage_snapshot_get_provider (const QuotaUsageSnapshot *snapshot,
                                                              const gchar *provider);
const QuotaProviderUsage *quota_usage_snapshot_get_provider_at (const QuotaUsageSnapshot *snapshot,
                                                                 guint index);
gboolean quota_usage_snapshot_is_stale (const QuotaUsageSnapshot *snapshot);
gboolean quota_usage_snapshot_equal (const QuotaUsageSnapshot *a,
                                     const QuotaUsageSnapshot *b);

const gchar *quota_provider_usage_get_source (const QuotaProviderUsage *provider);
const gchar *quota_provider_usage_get_name (const QuotaProviderUsage *provider);
const gchar *quota_provider_usage_get_status (const QuotaProviderUsage *provider);
const gchar *quota_provider_usage_get_updated_at (const QuotaProviderUsage *provider);
guint quota_provider_usage_get_window_count (const QuotaProviderUsage *provider);
const QuotaUsageWindow *quota_provider_usage_get_window (const QuotaProviderUsage *provider,
                                                         guint index);

const gchar *quota_usage_window_get_id (const QuotaUsageWindow *window);
const gchar *quota_usage_window_get_label (const QuotaUsageWindow *window);
const gchar *quota_usage_window_get_period (const QuotaUsageWindow *window);
const gchar *quota_usage_window_get_model (const QuotaUsageWindow *window);
const gchar *quota_usage_window_get_resets_at (const QuotaUsageWindow *window);
gboolean quota_usage_window_get_percent (const QuotaUsageWindow *window,
                                         gboolean remaining,
                                         gdouble *percent);

G_END_DECLS

#endif
