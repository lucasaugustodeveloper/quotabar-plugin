project(
  'quotabar-xfce',
  'c',
  version: '0.1.0',
  default_options: ['c_std=c11', 'warning_level=3', 'werror=true'],
)

gtk = dependency('gtk+-3.0', required: true)
xfce_panel = dependency('libxfce4panel-2.0', required: true)

shared_module(
  'quotabar',
  'src/plugin.c',
  dependencies: [gtk, xfce_panel],
  install: true,
  install_dir: join_paths(get_option('libdir'), 'xfce4', 'panel', 'plugins'),
)

abi_test = executable(
  'quotabar-xfce-abi-test',
  join_paths(meson.project_source_root(), '..', '..', 'tests', 't01_xfce_abi.c'),
  dependencies: [gtk, xfce_panel],
)
test('xfce-abi', abi_test)

subdir('data')
