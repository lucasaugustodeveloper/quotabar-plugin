#include <libxfce4panel/xfce-panel-plugin.h>

G_MODULE_EXPORT void
quotabar_plugin_init (XfcePanelPlugin *plugin)
{
  GtkWidget *label = gtk_label_new ("QuotaBar");

  gtk_container_add (GTK_CONTAINER (plugin), label);
  gtk_widget_show (label);
}
