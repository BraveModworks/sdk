# Tab mouse actions example

Double-click a tab to close it, or scroll over the tab strip to switch tabs.
Pinned tabs ignore the double-click.

```sh
cargo run --locked -p bms-sdk -- test --host mock examples/tab-mouse-actions --scenario examples/fixtures/tab-mouse-actions.json
```

This is an offline example. It doesn't change a real browser.
