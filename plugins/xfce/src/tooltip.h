#ifndef QUOTABAR_TOOLTIP_H
#define QUOTABAR_TOOLTIP_H

#include "usage-model.h"
#include <gtk/gtk.h>

GtkWidget *quota_tooltip_create (const gchar *provider_id,
                                 const QuotaProviderUsage *provider,
                                 gboolean stale);

#endif
