configure_file(
  input: 'quotabar.desktop.in',
  output: 'quotabar.desktop',
  copy: true,
  install: true,
  install_dir: join_paths(get_option('datadir'), 'xfce4', 'panel', 'plugins'),
)

install_data(
  join_paths(meson.project_source_root(), '..', '..', 'quotabar.png'),
  install_dir: join_paths(get_option('datadir'), 'icons', 'hicolor', '128x128', 'apps'),
  rename: 'quotabar.png',
)
