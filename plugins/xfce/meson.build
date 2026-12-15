project(
  'quotabar-xfce',
  'c',
  version: '0.1.0',
  default_options: ['c_std=c11', 'warning_level=3', 'werror=true'],
)

gtk = dependency('gtk+-3.0', required: true)
xfce_panel = dependency('libxfce4panel-2.0', required: true)
json_glib = dependency('json-glib-1.0', required: true)
gio_unix = dependency('gio-unix-2.0', required: true)

shared_module(
  'quotabar',
  ['src/plugin.c', 'src/usage-model.c', 'src/presentation.c', 'src/tooltip.c', 'src/ipc-client.c'],
  dependencies: [gtk, xfce_panel, json_glib, gio_unix],
  install: true,
  install_dir: join_paths(get_option('libdir'), 'xfce4', 'panel', 'plugins'),
)

abi_test = executable(
  'quotabar-xfce-abi-test',
  join_paths(meson.project_source_root(), '..', '..', 'tests', 't01_xfce_abi.c'),
  dependencies: [gtk, xfce_panel],
)
test('xfce-abi', abi_test)

panel_model_test = executable(
  'quotabar-panel-model-test',
  ['src/usage-model.c', 'src/presentation.c', 'src/ipc-client.c', join_paths(meson.project_source_root(), '..', '..', 'tests', 't07_panel_model.c')],
  dependencies: [json_glib, gio_unix],
  c_args: ['-DQUOTABAR_TEST_ROOT="' + join_paths(meson.project_source_root(), '..', '..').replace('\\', '\\\\') + '"'],
)
test('panel-model', panel_model_test)

hover_refresh_test = executable(
  'quotabar-hover-refresh-test',
  ['src/usage-model.c', 'src/presentation.c', 'src/tooltip.c', 'src/ipc-client.c', join_paths(meson.project_source_root(), '..', '..', 'tests', 't07_hover_refresh.c')],
  dependencies: [gtk, xfce_panel, json_glib, gio_unix],
)
test('hover-refresh', hover_refresh_test)

subdir('data')
