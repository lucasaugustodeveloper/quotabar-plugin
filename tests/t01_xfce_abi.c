#include <libxfce4panel/xfce-panel-plugin.h>

int
main (void)
{
  return xfce_panel_plugin_get_type () == 0;
}
