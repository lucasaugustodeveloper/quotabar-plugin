#ifndef QUOTABAR_IPC_CLIENT_H
#define QUOTABAR_IPC_CLIENT_H

#include <gio/gio.h>
#include "usage-model.h"

G_BEGIN_DECLS

typedef struct _QuotaIpcClient QuotaIpcClient;
typedef void (*QuotaIpcCallback) (QuotaIpcClient *client,
                                  QuotaUsageSnapshot *snapshot,
                                  const GError *error,
                                  gpointer user_data);
typedef void (*QuotaIpcSettingsCallback) (QuotaIpcClient *client,
                                          const gchar *settings_json,
                                          const GError *error,
                                          gpointer user_data);

#define QUOTA_TYPE_IPC_CLIENT (quota_ipc_client_get_type ())
#define QUOTA_IPC_CLIENT(obj) (G_TYPE_CHECK_INSTANCE_CAST ((obj), QUOTA_TYPE_IPC_CLIENT, QuotaIpcClient))
#define QUOTA_IS_IPC_CLIENT(obj) (G_TYPE_CHECK_INSTANCE_TYPE ((obj), QUOTA_TYPE_IPC_CLIENT))
GType quota_ipc_client_get_type (void);
QuotaIpcClient *quota_ipc_client_new (void);
QuotaIpcClient *quota_ipc_client_new_for_socket (const gchar *socket_path);
void quota_ipc_client_request_snapshot (QuotaIpcClient *client,
                                        QuotaIpcCallback callback,
                                        gpointer user_data);
void quota_ipc_client_request_refresh (QuotaIpcClient *client,
                                       QuotaIpcCallback callback,
                                       gpointer user_data);
void quota_ipc_client_request_settings (QuotaIpcClient *client,
                                        QuotaIpcSettingsCallback callback,
                                        gpointer user_data);
void quota_ipc_client_update_settings (QuotaIpcClient *client,
                                      const gchar *patch_json,
                                      QuotaIpcSettingsCallback callback,
                                      gpointer user_data);
void quota_ipc_client_cancel (QuotaIpcClient *client);

G_END_DECLS

#endif
