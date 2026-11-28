# Author-defined chrome palettes

The grouped settings file defines the selector and its default. The version 2
theme payload supplies an opaque, accessible palette for each author-defined
option. No theme name is reserved. The host owns the eligible chrome surface;
private windows and accessibility overrides always retain stock colors.

From the repository root:

```sh
cargo run --locked -p bms-sdk -- lint examples/theme-presets
cargo run --locked -p bms-sdk -- test --host mock examples/theme-presets --scenario examples/fixtures/theme-presets.json
```

This is an offline mock/unsigned preview, not native rendering or installation.
